import { useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from "react";

import type { AppliedStep, HistoryState, ReusableTask, ReusableTaskExceptionPolicy, ReusableTaskSchema } from "../../bridge";
import { busyDescribedBy } from "../../busyReasons";
import { ModalDialog } from "../../components/ModalDialog";
import { createReusableTaskExceptionPolicy, exceptionPolicyMatchesSchema } from "./reusableTaskExceptions";
import { plural } from "../../plural";
import { EMPTY_HISTORY } from "../prepare/prepareModel";
import { taskCleaning, unrepeatedChanges } from "./taskDraft";
import { useReusableTasks } from "./useReusableTasks";

interface ReusableTaskPanelProps {
  connected: boolean;
  blocked: boolean;
  schema: ReusableTaskSchema | null;
  draft: Omit<ReusableTask, "name"> | null;
  /** The changes made in Limpiar, which a task saved now would repeat. */
  steps?: AppliedStep[];
  history?: HistoryState;
  onApply: (task: ReusableTask) => void;
  onPrepareImport?: (taskId: string, task: ReusableTask) => void;
  pendingTaskId?: string | null;
  pendingTaskName?: string | null;
  onClearPendingImport?: () => void;
}

/** TXT-04: the privacy of a task in words, as Entregar names it. */
const PRIVACY_MODE_TEXT: Record<string, string> = {
  none: "sin protección adicional",
  mask: "columnas personales enmascaradas",
  hash: "columnas personales seudonimizadas (hash con sal)",
};

type TaskCleaningSource = Pick<ReusableTask, "cleaning" | "recipe">;

/** «4 cambios de la propuesta» and «la receta «Cierre»», the ones there are. */
function taskCleaningParts({ cleaning, recipe }: TaskCleaningSource): string[] {
  const changes = (cleaning?.accepted.length ?? 0) + (cleaning?.normalizeColumnNames ? 1 : 0);
  return [
    ...(changes > 0 ? [plural(changes, "cambio de la propuesta", "cambios de la propuesta")] : []),
    ...(recipe ? [`la receta «${recipe.name}»`] : []),
  ];
}

function taskCleaningText(task: TaskCleaningSource): string {
  return taskCleaningParts(task).join(" y ") || "Sin cambios guardados";
}

/** After reading a file for a task: what it brings, before preparing anything. */
export function TaskApplicationReview({ task, importProfileUsed, schemaMismatchConfirmed, onApply, onDismiss }: {
  task: ReusableTask;
  importProfileUsed: boolean;
  schemaMismatchConfirmed: boolean;
  onApply: () => void;
  onDismiss: () => void;
}) {
  return (
    <ModalDialog
      role="dialog"
      labelledBy="reusable-task-apply-title"
      describedBy="reusable-task-apply-description"
      onDismiss={onDismiss}
    >
      <p className="eyebrow">Tarea reutilizable</p>
      <h2 id="reusable-task-apply-title">Revisa la configuración guardada</h2>
      <p id="reusable-task-apply-description">
        Se importó el archivo con {importProfileUsed ? `el perfil de “${task.name}”` : "la interpretación predeterminada"}.
      </p>
      <div className="sheet-import-summary">
        <dl>
          <div>
            <dt>Limpieza</dt>
            <dd>{taskCleaningText(task)}</dd>
          </div>
          <div>
            <dt>Reglas de calidad</dt>
            <dd>{task.qualityRules.length}</dd>
          </div>
          <div>
            <dt>Salida y privacidad</dt>
            <dd>{task.outputFormat.toUpperCase()} · {PRIVACY_MODE_TEXT[task.privacyMode] ?? "protección desconocida"}</dd>
          </div>
        </dl>
      </div>
      {schemaMismatchConfirmed && (
        <p className="notice" role="note">
          Confirmaste un esquema distinto. Las decisiones de conversión ligadas al esquema guardado quedan invalidadas. Revisa las columnas de la receta y las reglas antes de continuar.
        </p>
      )}
      <p className="notice" role="note">
        Limpiar traerá los cambios marcados. Tus datos no cambian hasta que pulses «Aplicar».
      </p>
      <div className="sheet-dialog__actions">
        <button type="button" className="secondary-action" onClick={onDismiss}>
          Seguir sin esos ajustes
        </button>
        <button type="button" className="primary-action" onClick={onApply}>
          Aplicar tarea guardada
        </button>
      </div>
    </ModalDialog>
  );
}

/** What the current configuration would leave in a task. */
function draftContents(draft: Pick<ReusableTask, "cleaning" | "recipe" | "reportDesign">): string {
  return new Intl.ListFormat("es").format([
    "la lectura",
    ...taskCleaningParts(draft),
    "las reglas",
    "el formato de salida",
    ...(draft.reportDesign ? ["el informe de Power BI"] : []),
  ]);
}

export function ReusableTaskPanel({
  connected,
  blocked,
  schema,
  draft: configuration,
  steps = [],
  history = EMPTY_HISTORY,
  onApply,
  onPrepareImport = () => undefined,
  pendingTaskId = null,
  pendingTaskName = null,
  onClearPendingImport = () => undefined,
}: ReusableTaskPanelProps) {
  const reusableTasks = useReusableTasks({ connected, blocked });
  const cleaning = taskCleaning(steps);
  const draft = configuration && cleaning ? { ...configuration, cleaning } : configuration;
  const unrepeated = unrepeatedChanges(steps, history);
  const [selectedTaskId, setSelectedTaskId] = useState("");
  const [taskName, setTaskName] = useState("");
  const [exceptionPolicyDraft, setExceptionPolicyDraft] = useState<ReusableTaskExceptionPolicy | null>(null);
  const [reviewedSchema, setReviewedSchema] = useState<{ taskId: string; fingerprint: string } | null>(null);
  const [saveMessage, setSaveMessage] = useState<string | null>(null);
  // PROD-07: deleting a task asks once, inline, before it is gone.
  const [confirmingDelete, setConfirmingDelete] = useState(false);
  const [deletedTaskName, setDeletedTaskName] = useState<string | null>(null);
  // Focus follows the inline confirmation: safe button on open, a logical place on close.
  const keepButtonRef = useRef<HTMLButtonElement>(null);
  const deleteButtonRef = useRef<HTMLButtonElement>(null);
  const selectRef = useRef<HTMLSelectElement>(null);
  const summaryRef = useRef<HTMLElement>(null);
  const [focusTarget, setFocusTarget] = useState<"keep" | "delete" | "select" | null>(null);
  useEffect(() => {
    if (focusTarget === null) return;
    if (focusTarget === "keep") keepButtonRef.current?.focus();
    else if (focusTarget === "delete") deleteButtonRef.current?.focus();
    else (selectRef.current ?? summaryRef.current)?.focus();
    setFocusTarget(null);
  }, [focusTarget]);
  const schemaFingerprint = useMemo(() => schema === null ? null : JSON.stringify(schema), [schema]);
  const openedTask = reusableTasks.openedTask?.id === selectedTaskId
    ? reusableTasks.openedTask.task
    : null;
  const checkedCompatibility = reusableTasks.schemaCheck?.taskId === selectedTaskId
    ? reusableTasks.schemaCheck.compatibility
    : null;
  const reviewIsCurrent = schemaFingerprint !== null
    && reviewedSchema?.taskId === selectedTaskId
    && reviewedSchema.fingerprint === schemaFingerprint;
  const canApply = !blocked
    && !reusableTasks.isBusy
    && openedTask !== null
    && exceptionPolicyMatchesSchema(exceptionPolicyDraft ?? undefined, openedTask.importProfile.schema)
    && reviewIsCurrent
    && checkedCompatibility?.status === "ready";
  const canPrepareImport = !blocked && !reusableTasks.isBusy && openedTask !== null;

  async function openAndReviewTask(taskId: string) {
    if (!taskId || reusableTasks.isBusy) return;
    reusableTasks.clearError();
    setSaveMessage(null);
    setReviewedSchema(null);
    const task = await reusableTasks.open(taskId);
    if (!task) return;
    setExceptionPolicyDraft(task.exceptionPolicy ?? createReusableTaskExceptionPolicy(task.importProfile.schema, task.recipe) ?? null);
    if (schema === null || schemaFingerprint === null) return;
    const compatibility = await reusableTasks.checkSchema(taskId, schema);
    if (compatibility) {
      setReviewedSchema({ taskId, fingerprint: schemaFingerprint });
    }
  }

  async function saveCurrentTask(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedName = taskName.trim();
    if (!draft || !trimmedName || reusableTasks.isBusy) return;
    reusableTasks.clearError();
    setSaveMessage(null);
    const saved = await reusableTasks.save(null, { ...draft, name: trimmedName });
    if (saved) {
      setTaskName("");
      setSelectedTaskId(saved.id);
      setReviewedSchema(null);
      setSaveMessage(`Tarea “${saved.name}” guardada en este equipo.`);
      if (schema !== null && schemaFingerprint !== null) {
        const compatibility = await reusableTasks.checkSchema(saved.id, schema);
        if (compatibility) {
          setReviewedSchema({ taskId: saved.id, fingerprint: schemaFingerprint });
        }
      }
    }
  }

  function applySelectedTask() {
    if (!canApply || !openedTask) return;
    void persistTaskPolicy(openedTask).then((task) => {
      if (task) onApply(task);
    });
  }

  function prepareSelectedTask() {
    if (!canPrepareImport || !openedTask) return;
    void persistTaskPolicy(openedTask).then((task) => {
      if (task) onPrepareImport(selectedTaskId, task);
    });
  }

  async function persistTaskPolicy(task: ReusableTask): Promise<ReusableTask | null> {
    const policy = exceptionPolicyDraft ?? undefined;
    const nextTask: ReusableTask = { ...task };
    if (policy) nextTask.exceptionPolicy = policy;
    else delete nextTask.exceptionPolicy;
    if (JSON.stringify(task.exceptionPolicy) === JSON.stringify(policy)) return nextTask;
    const saved = await reusableTasks.save(selectedTaskId, nextTask);
    return saved ? nextTask : null;
  }

  function cancelDelete() {
    setConfirmingDelete(false);
    setFocusTarget("delete");
  }

  function onConfirmationKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    cancelDelete();
  }

  const catalogReady = reusableTasks.catalogState === "ready";
  // Nothing saved and nothing to save from: no row at all, nor one that shows
  // up for an instant while the catalog is read.
  if (draft === null && !pendingTaskId && !deletedTaskName && reusableTasks.tasks.length === 0
    && (catalogReady || reusableTasks.catalogState === "unavailable" || reusableTasks.catalogState === "loading")) return null;

  const summaryDetail = !catalogReady
    ? ""
    : reusableTasks.tasks.length === 0
      ? "Ninguna tarea guardada"
      : plural(reusableTasks.tasks.length, "tarea guardada", "tareas guardadas");
  const showSaveForm = draft !== null || reusableTasks.tasks.length > 0;

  return (
    <details className="load-secondary reusable-task-panel">
      <summary ref={summaryRef}>
        <span>Reutilizar una tarea</span>
        <small>{summaryDetail}</small>
      </summary>
      <div className="load-secondary__content">
        {reusableTasks.catalogState === "loading" && (
          <div className="reusable-task-panel__catalog-status">
            <p className="recipe-hint" role="status">Cargando tareas guardadas…</p>
            <button
              type="button"
              className="secondary-action"
              onClick={() => void reusableTasks.cancelRefresh()}
            >
              Cancelar carga
            </button>
          </div>
        )}
        {reusableTasks.catalogState === "unavailable" && (
          <p className="recipe-hint" role="status">Las tareas reutilizables están disponibles en la aplicación de escritorio.</p>
        )}
        {reusableTasks.catalogState === "error" && (
          <div>
            <p className="recipe-error" role="alert">No se pudieron cargar las tareas guardadas.</p>
            <button
              type="button"
              className="secondary-action"
              onClick={() => void reusableTasks.refresh()}
            >
              Reintentar carga
            </button>
          </div>
        )}
        {reusableTasks.catalogState === "cancelled" && (
          <div>
            <p className="recipe-hint" role="status">La carga de tareas se canceló.</p>
            <button
              type="button"
              className="secondary-action"
              onClick={() => void reusableTasks.refresh()}
            >
              Reintentar carga
            </button>
          </div>
        )}
        {reusableTasks.error && <p className="recipe-error" role="alert">{reusableTasks.error}</p>}

        {reusableTasks.catalogState === "ready" && (
          <section aria-label="Tareas guardadas">
            {reusableTasks.tasks.length === 0 ? (
              <p className="recipe-hint">Todavía no hay tareas guardadas. Una tarea repite la lectura, la limpieza y la entrega con otro archivo.</p>
            ) : (
              <div className="reusable-task-panel__select-row">
                <label htmlFor="reusable-task-select">Tarea guardada</label>
                <select
                  ref={selectRef}
                  id="reusable-task-select"
                  value={selectedTaskId}
                  onChange={(event) => {
                    const taskId = event.target.value;
                    setSelectedTaskId(taskId);
                    setConfirmingDelete(false);
                    setDeletedTaskName(null);
                    setReviewedSchema(null);
                    setExceptionPolicyDraft(null);
                    setSaveMessage(null);
                    reusableTasks.clearError();
                    if (taskId) void openAndReviewTask(taskId);
                  }}
                  disabled={blocked || reusableTasks.isBusy}
                  aria-describedby={busyDescribedBy(blocked)}
                >
                  <option value="">Selecciona una tarea</option>
                  {reusableTasks.tasks.map((task) => (
                    <option key={task.id} value={task.id}>{task.name}</option>
                  ))}
                </select>
                {selectedTaskId && !confirmingDelete && (
                  <button
                    ref={deleteButtonRef}
                    type="button"
                    className="secondary-action"
                    onClick={() => {
                      setConfirmingDelete(true);
                      setFocusTarget("keep");
                    }}
                    disabled={blocked || reusableTasks.isBusy}
                    aria-describedby={busyDescribedBy(blocked)}
                  >
                    Eliminar tarea
                  </button>
                )}
              </div>
            )}
            {selectedTaskId && confirmingDelete && (() => {
              const deletingName = reusableTasks.tasks.find((task) => task.id === selectedTaskId)?.name ?? "la tarea";
              return (
                <div
                  className="notice notice--warning"
                  role="group"
                  aria-labelledby="reusable-task-delete-question"
                  onKeyDown={onConfirmationKeyDown}
                >
                  <p id="reusable-task-delete-question">¿Eliminar «{deletingName}»? Se borra de este equipo y no se puede deshacer; tus archivos y proyectos no cambian.</p>
                  <button
                    type="button"
                    className="danger-action"
                    disabled={blocked || reusableTasks.isBusy}
                    aria-describedby={busyDescribedBy(blocked)}
                    onClick={async () => {
                      const removed = await reusableTasks.remove(selectedTaskId);
                      setConfirmingDelete(false);
                      if (!removed) {
                        setFocusTarget("delete");
                        return;
                      }
                      setFocusTarget("select");
                      setDeletedTaskName(deletingName);
                      setSelectedTaskId("");
                      setReviewedSchema(null);
                      setExceptionPolicyDraft(null);
                    }}
                  >
                    Eliminar definitivamente
                  </button>
                  <button ref={keepButtonRef} type="button" className="secondary-action" onClick={cancelDelete}>
                    Conservar
                  </button>
                </div>
              );
            })()}
            {deletedTaskName && <p className="notice notice--success" role="status">Se eliminó la tarea «{deletedTaskName}».</p>}

            {selectedTaskId && reusableTasks.workingAction === "open" && (
              <p className="recipe-hint" role="status">Abriendo y revisando la tarea guardada…</p>
            )}
            {selectedTaskId && reusableTasks.workingAction === "check_schema" && (
              <p className="recipe-hint" role="status">Comparando el esquema de entrada…</p>
            )}

            {openedTask && (
              <div className="sheet-import-summary" aria-label="Resumen de la tarea guardada">
                <h4>Configuración que se reutilizará</h4>
                <dl>
                  <div>
                    <dt>Perfil de importación</dt>
                    <dd>
                      {openedTask.importProfile.format.toUpperCase()} · {openedTask.importProfile.schema.length} columnas ·
                      {" "}{openedTask.importProfile.headerMode === "generated"
                        ? "encabezados generados"
                        : openedTask.importProfile.headerMode === "firstRow"
                          ? "encabezados de la primera fila"
                          : "sin selección de encabezados"}
                    </dd>
                  </div>
                  <div>
                    <dt>Limpieza</dt>
                    <dd>{taskCleaningText(openedTask)}</dd>
                  </div>
                  {exceptionPolicyDraft && (
                    <div>
                      <dt>Decisiones de conversión</dt>
                      <dd>
                        {exceptionPolicyDraft.conversions.length} decisión{exceptionPolicyDraft.conversions.length === 1 ? "" : "es"} sobre valores que no se pueden convertir
                      </dd>
                    </div>
                  )}
                  <div>
                    <dt>Validación y salida</dt>
                    <dd>
                      {openedTask.qualityRules.length} reglas · {openedTask.outputFormat.toUpperCase()} · {PRIVACY_MODE_TEXT[openedTask.privacyMode] ?? "protección desconocida"}{openedTask.reportDesign && " · informe de Power BI"}
                    </dd>
                  </div>
                </dl>
                {openedTask.importProfile.schema.length > 0 && (
                  <p>Columnas esperadas: {openedTask.importProfile.schema.map((column) => column.name).join(", ")}</p>
                )}
                {exceptionPolicyDraft && (
                  <fieldset className="reusable-task-panel__exceptions">
                    <legend>Si un valor no coincide</legend>
                    {exceptionPolicyDraft.conversions.map((decision, index) => (
                      <label key={`${decision.kind}-${decision.column}-${index}`}>
                        <span>{decision.column} · {decision.kind === "date" ? "fecha" : "tipo"}</span>
                        <select
                          aria-label={`Valores no interpretables en ${decision.column}`}
                          value={decision.onInvalid}
                          disabled={blocked || reusableTasks.isBusy}
                          aria-describedby={busyDescribedBy(blocked)}
                          onChange={(event) => {
                            const onInvalid = event.target.value as typeof decision.onInvalid;
                            setExceptionPolicyDraft((current) => current ? {
                              ...current,
                              conversions: current.conversions.map((candidate, candidateIndex) =>
                                candidateIndex === index ? { ...candidate, onInvalid } : candidate),
                            } : current);
                          }}
                        >
                          <option value="review">Dejar para revisar</option>
                          <option value="nullify">Convertir en nulo</option>
                          <option value="excludeRow">Excluir fila</option>
                        </select>
                      </label>
                    ))}
                    <p className="recipe-hint">
                      La decisión se guarda con la tarea al prepararla o aplicarla. Solo se usa si el esquema es idéntico, al aplicar las transformaciones de la receta.
                    </p>
                  </fieldset>
                )}
              </div>
            )}

            {selectedTaskId && schema === null && (
              <p className="recipe-hint" role="status">
                Abre un archivo para comprobar su esquema antes de usar esta tarea.
              </p>
            )}
            {selectedTaskId && schema !== null && !reviewIsCurrent && (
              <p className="recipe-hint" role="status">
                {openedTask
                  ? "El esquema cambió desde la última revisión. Vuelve a revisar la tarea."
                  : "Revisa la tarea para comparar su esquema con el archivo actual."}
              </p>
            )}
            {reviewIsCurrent && checkedCompatibility?.status === "ready" && (
              <p className="notice notice--success" role="status">
                El esquema es compatible. Puedes aplicar la configuración guardada.
              </p>
            )}
            {reviewIsCurrent && checkedCompatibility?.status === "review_required" && (
              <div className="notice notice--error" role="alert">
                <strong>El esquema cambió; revisa las diferencias antes de continuar.</strong>
                <ul className="reusable-task-panel__differences">
                  {checkedCompatibility.missingColumns.map((column) => (
                    <li key={`missing-${column}`}>Falta la columna “{column}”.</li>
                  ))}
                  {checkedCompatibility.addedColumns.map((column) => (
                    <li key={`added-${column}`}>Se agregó la columna “{column}”.</li>
                  ))}
                  {checkedCompatibility.changedTypes.map((change) => (
                    <li key={`type-${change.column}`}>
                      “{change.column}” cambió de {change.expected} a {change.actual}.
                    </li>
                  ))}
                  {checkedCompatibility.orderChanged && <li>Cambió el orden de las columnas.</li>}
                </ul>
              </div>
            )}

            {selectedTaskId && (
              <div className="reusable-task-panel__actions">
                <button
                  type="button"
                  className="primary-action"
                  onClick={prepareSelectedTask}
                  aria-disabled={!canPrepareImport || undefined}
                  aria-describedby={busyDescribedBy(blocked)}
                >
                  {pendingTaskId === selectedTaskId ? "Se usará en la próxima importación" : "Usar en la próxima importación"}
                </button>
                {schema !== null && (
                  <button
                    type="button"
                    className="secondary-action"
                    onClick={applySelectedTask}
                    aria-disabled={!canApply || undefined}
                    aria-describedby={busyDescribedBy(blocked)}
                  >
                    Aplicar al archivo actual
                  </button>
                )}
              </div>
            )}

            {pendingTaskId && (
              <div className="notice notice--success reusable-task-panel__pending" role="status">
                <span>
                  La tarea “{pendingTaskName ?? reusableTasks.tasks.find((task) => task.id === pendingTaskId)?.name ?? "guardada"}” se usará en la próxima importación. Limpiar traerá los cambios marcados. Tus datos no cambian hasta que pulses «Aplicar».
                </span>
                <button type="button" className="inline-action" onClick={onClearPendingImport} disabled={blocked} aria-describedby={busyDescribedBy(blocked)}>
                  Quitar
                </button>
              </div>
            )}

            {showSaveForm && (
            <form className="project-save reusable-task-panel__save" onSubmit={(event) => void saveCurrentTask(event)}>
              <label htmlFor="reusable-task-name">Guardar la configuración actual como tarea</label>
              <div>
                <input
                  id="reusable-task-name"
                  value={taskName}
                  maxLength={128}
                  onChange={(event) => {
                    setTaskName(event.target.value);
                    setSaveMessage(null);
                    reusableTasks.clearError();
                  }}
                  placeholder="Nombre de la tarea"
                  disabled={!draft || blocked || reusableTasks.isBusy}
                  aria-describedby={busyDescribedBy(blocked, "reusable-task-name-help")}
                />
                <button
                  type="submit"
                  className="secondary-action"
                  disabled={!draft || !taskName.trim() || blocked || reusableTasks.isBusy}
                  aria-describedby={busyDescribedBy(blocked)}
                >
                  {reusableTasks.workingAction === "save" ? "Guardando…" : "Guardar"}
                </button>
              </div>
              <small id="reusable-task-name-help">
                {draft
                  ? `Se guardan ${draftContents(draft)}.`
                  : "Para guardar una tarea, carga antes un archivo."}
              </small>
              {draft && unrepeated.length > 0 && (
                <small>
                  {unrepeated.length === 1 ? "Este cambio no se repetirá" : "Estos cambios no se repetirán"}: {unrepeated.map((change) => `«${change}»`).join(", ")}.
                </small>
              )}
            </form>
            )}
            {saveMessage && <p className="notice notice--success" role="status">{saveMessage}</p>}
          </section>
        )}
      </div>
    </details>
  );
}
