import { useEffect, useRef, useState } from "react";

import { busyDescribedBy } from "../../busyReasons";
import { ModalDialog } from "../../components/ModalDialog";
import type { ProjectSummary, ProjectVersionSummary } from "../../bridge";
import {
  MAX_PROJECT_NAME_LENGTH,
  suggestedProjectName,
  projectDate,
  validateProjectName,
  type ProjectCatalogState,
  type ProjectDeletionState,
  type ProjectAutoSaveState,
  type ProjectOperationState,
  type ProjectVersionsState,
} from "./projectModel";
import { formatBytes } from "../../format";

interface ProjectsPanelProps {
  catalog: ProjectCatalogState;
  catalogCancellationPending?: boolean;
  operation: ProjectOperationState;
  deletion: ProjectDeletionState;
  activeProject: ProjectSummary | null;
  versions: ProjectVersionsState;
  autoSave: ProjectAutoSaveState;
  autoSaveEnabled: boolean;
  datasetFileName: string | null;
  disabled: boolean;
  openCancellationPending?: boolean;
  restoreCancellationPending?: boolean;
  saveCancellationPending?: boolean;
  autoSaveCancellationPending?: boolean;
  deleteCancellationPending?: boolean;
  versionsCancellationPending?: boolean;
  onSave: (name: string) => void;
  /** UX-17: save the open project's data under a new name, as a new project. */
  onSaveCopy?: (name: string) => void;
  onCancelCatalogLoad?: () => void;
  onCancelSave?: () => void;
  onOpen: (projectId: string) => void;
  onCancelOpen?: () => void;
  onRestore: (projectId: string, versionId: number) => void;
  onCancelRestore?: () => void;
  onCancelAutoSave?: () => void;
  onAutoSaveChange: (enabled: boolean) => void;
  onDeleteRequest: (project: ProjectSummary) => void;
  onDeleteCancel: () => void;
  onDeleteConfirm: () => void;
  onCancelDeleteOperation?: () => void;
  onCancelVersionsLoad?: () => void;
  onRetryVersions?: () => void;
  onRetry: () => void;
  onClearFeedback: () => void;
}

export function ProjectsPanel({
  catalog,
  catalogCancellationPending = false,
  operation,
  deletion,
  activeProject,
  versions,
  autoSave,
  autoSaveEnabled,
  datasetFileName,
  disabled,
  openCancellationPending = false,
  restoreCancellationPending = false,
  saveCancellationPending = false,
  autoSaveCancellationPending = false,
  deleteCancellationPending = false,
  versionsCancellationPending = false,
  onSave,
  onSaveCopy,
  onCancelCatalogLoad,
  onCancelSave,
  onOpen,
  onCancelOpen,
  onRestore,
  onCancelRestore,
  onCancelAutoSave,
  onAutoSaveChange,
  onDeleteRequest,
  onDeleteCancel,
  onDeleteConfirm,
  onCancelDeleteOperation,
  onCancelVersionsLoad,
  onRetryVersions,
  onRetry,
  onClearFeedback,
}: ProjectsPanelProps) {
  const [name, setName] = useState("");
  const [versionToRestore, setVersionToRestore] = useState<ProjectVersionSummary | null>(null);
  const validation = validateProjectName(name);

  useEffect(() => {
    setName(activeProject?.name ?? suggestedProjectName(datasetFileName));
    // Another project (`id`) resets the name even when it is the same text.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id, activeProject?.name, datasetFileName]);

  // ACC-05: after saving or deleting, the button that had the focus may be
  // gone; the result message takes it so keyboard users keep their place.
  const resultRef = useRef<HTMLParagraphElement>(null);
  const operationResult = operation.kind === "success" || operation.kind === "error" ? operation.message : null;
  useEffect(() => {
    if (operationResult === null) return;
    const active = document.activeElement;
    if (active === null || active === document.body) resultRef.current?.focus();
  }, [operationResult]);

  if (catalog.kind === "unavailable") return null;

  const projects = catalog.kind === "ready" ? catalog.projects : [];
  const recovery = catalog.kind === "ready" ? catalog.recoveryCandidate : null;
  const hasProjectOptions = Boolean(datasetFileName) || projects.length > 0;
  const operationMessage = operation.kind === "working"
    ? (() => {
        switch (operation.operation) {
          case "open":
            return openCancellationPending ? "Cancelando apertura del proyecto…" : "Abriendo proyecto…";
          case "restore":
            return restoreCancellationPending ? "Cancelando restauración de versión…" : "Restaurando versión…";
          case "save":
            return saveCancellationPending ? "Cancelando guardado del proyecto…" : "Guardando proyecto…";
          case "delete":
            return deleteCancellationPending ? "Cancelando eliminación del proyecto…" : "Eliminando proyecto…";
          default:
            return "Procesando proyecto…";
        }
      })()
    : "";

  return (
    <section className="projects" aria-labelledby="projects-title" aria-busy={disabled} aria-describedby={busyDescribedBy(disabled)}>
      <div className="projects__heading">
        <div>
          <p className="eyebrow">Continuidad local</p>
          <h3 id="projects-title">Proyectos</h3>
          <p>Continúa la última sesión o abre un proyecto guardado. Guarda y administra copias desde las opciones secundarias.</p>
        </div>
      </div>

      {catalog.kind === "loading" && (
        <div className="notice projects__operation">
          <p role="status">
            {catalogCancellationPending ? "Cancelando carga de proyectos…" : "Cargando proyectos locales…"}
          </p>
          {onCancelCatalogLoad && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelCatalogLoad}
              disabled={catalogCancellationPending}
            >
              {catalogCancellationPending ? "Cancelando…" : "Cancelar carga"}
            </button>
          )}
        </div>
      )}
      {catalog.kind === "cancelled" && (
        <div className="notice" role="status">
          <span>Se canceló la carga de proyectos locales.</span>
          <button type="button" className="secondary-action" onClick={onRetry} disabled={disabled}>
            Reintentar
          </button>
        </div>
      )}
      {catalog.kind === "error" && (
        <div className="notice notice--error" role="alert">
          <span>No se pudieron cargar los proyectos: {catalog.message}</span>
          <button type="button" className="secondary-action" onClick={onRetry} disabled={disabled}>Reintentar</button>
        </div>
      )}

      {recovery && (
        <div className="project-recovery">
          <div>
            <strong>Continuar la última sesión</strong>
            <span>{recovery.name} · {recovery.datasetFileName}</span>
          </div>
          <button type="button" className="primary-action" onClick={() => { if (!disabled) onOpen(recovery.id); }} aria-disabled={disabled || undefined} aria-describedby={busyDescribedBy(disabled)}>
            Recuperar proyecto
          </button>
        </div>
      )}

      {hasProjectOptions && (
        <details className="projects__options">
          <summary>{datasetFileName ? "Guardar y administrar proyectos" : "Abrir o administrar proyectos guardados"}</summary>
          <p>
            {datasetFileName
              ? `Guarda “${datasetFileName}” para continuar después. Aquí también puedes abrir o eliminar copias locales.`
              : "Abre o elimina las copias locales guardadas en este dispositivo."}
          </p>

          {datasetFileName && (
            <form className="project-save" onSubmit={(event) => { event.preventDefault(); if (!disabled && validation.valid) onSave(name); }} noValidate>
              <label htmlFor="project-name">Nombre del proyecto</label>
              <div>
                <input
                  id="project-name"
                  value={name}
                  maxLength={MAX_PROJECT_NAME_LENGTH}
                  onChange={(event) => { setName(event.target.value); onClearFeedback(); }}
                  disabled={disabled}
                  aria-invalid={!validation.valid && name.length > 0}
                  aria-describedby="project-name-help"
                />
                <button type="submit" className="primary-action" aria-disabled={disabled || !validation.valid || undefined} aria-describedby={busyDescribedBy(disabled)}>
                  {activeProject ? "Actualizar proyecto" : "Guardar proyecto nuevo"}
                </button>
                {activeProject && onSaveCopy && (
                  <button
                    type="button"
                    className="secondary-action"
                    disabled={disabled || !validation.valid || validation.name === activeProject.name}
                    onClick={() => onSaveCopy(name)}
                  >
                    Guardar como copia
                  </button>
                )}
              </div>
              <small id="project-name-help">Entre 1 y {MAX_PROJECT_NAME_LENGTH} caracteres; se recortan espacios al guardar.</small>
              {/* UX-17: say why the button is disabled. */}
              {!validation.valid && <small className="project-save__error" role="alert">{validation.message}</small>}
            </form>
          )}

          {catalog.kind === "ready" && projects.length === 0 && (
            <p className="projects__empty">Todavía no hay proyectos guardados.</p>
          )}
          {projects.length > 0 && (
            <ul className="project-list" aria-label="Proyectos guardados">
              {projects.map((project) => {
                const active = activeProject?.id === project.id;
                return (
                  <li key={project.id} className={active ? "project-list__active" : undefined}>
                    <div>
                      <strong>{project.name}{active ? " · activo" : ""}</strong>
                      <span>{project.datasetFileName} · {project.rowCount.toLocaleString("es-ES")} filas · {project.columnCount} columnas</span>
                      <small>Espacio persistente (snapshot + historial): {formatProjectStorage(project.storageBytes)}</small>
                      <small>Actualizado {projectDate(project.updatedAt)}</small>
                      {active && (
                        <div className="project-continuity">
                          <label className="project-autosave">
                            <input
                              type="checkbox"
                              checked={autoSaveEnabled}
                              onChange={(event) => onAutoSaveChange(event.target.checked)}
                              disabled={disabled}
                            />
                            <span>Autoguardar este proyecto</span>
                          </label>
                          <small>Hasta 5 versiones anteriores y 512 MiB. La última versión válida se conserva aunque supere la cuota.</small>
                          {autoSave.kind === "saving" && (
                            <div className="project-continuity__saving">
                              <small role="status">
                                {autoSaveCancellationPending
                                  ? "Cancelando guardado automático…"
                                  : "Guardando automáticamente…"}
                              </small>
                              {onCancelAutoSave && (
                                <button
                                  type="button"
                                  className="secondary-action"
                                  onClick={onCancelAutoSave}
                                  disabled={autoSaveCancellationPending}
                                >
                                  {autoSaveCancellationPending ? "Cancelando…" : "Cancelar autoguardado"}
                                </button>
                              )}
                            </div>
                          )}
                          {autoSave.kind === "saved" && <small role="status">Guardado automáticamente · {projectDate(autoSave.savedAt)}</small>}
                          {autoSave.kind === "cancelled" && <small role="status">Se canceló el guardado automático: el último cambio no está guardado.</small>}
                          {autoSave.kind === "error" && <small className="project-autosave__error" role="alert">Error al guardar automáticamente: {autoSave.message}</small>}
                          {versions.kind === "loading" && (
                            <div className="project-continuity__saving">
                              <small role="status">
                                {versionsCancellationPending ? "Cancelando carga de versiones…" : "Cargando versiones…"}
                              </small>
                              {onCancelVersionsLoad && (
                                <button
                                  type="button"
                                  className="secondary-action"
                                  onClick={onCancelVersionsLoad}
                                  disabled={versionsCancellationPending}
                                >
                                  {versionsCancellationPending ? "Cancelando…" : "Cancelar carga"}
                                </button>
                              )}
                            </div>
                          )}
                          {versions.kind === "cancelled" && (
                            <div className="project-continuity__saving">
                              <small role="status">Se canceló la carga de versiones.</small>
                              {onRetryVersions && (
                                <button type="button" className="secondary-action" onClick={onRetryVersions} disabled={disabled}>
                                  Reintentar carga
                                </button>
                              )}
                            </div>
                          )}
                          {versions.kind === "error" && (
                            <div className="project-continuity__saving">
                              <small className="project-autosave__error" role="alert">
                                No se pudieron cargar las versiones: {versions.message}
                              </small>
                              {onRetryVersions && (
                                <button type="button" className="secondary-action" onClick={onRetryVersions} disabled={disabled}>
                                  Reintentar carga
                                </button>
                              )}
                            </div>
                          )}
                          {versions.kind === "ready" && versions.versions.length > 0 && (
                            <details className="project-versions">
                              <summary>Versiones anteriores ({versions.versions.length})</summary>
                              <ul>
                                {versions.versions.map((version) => (
                                  <li key={version.id}>
                                    <span>{projectDate(version.createdAt)} · {version.rowCount.toLocaleString("es-ES")} filas · {formatProjectStorage(version.storageBytes)}</span>
                                    <button
                                      type="button"
                                      className="secondary-action"
                                      disabled={disabled}
                                      onClick={() => setVersionToRestore(version)}
                                      aria-label={`Restaurar versión del ${projectDate(version.createdAt)}`}
                                    >
                                      Restaurar
                                    </button>
                                  </li>
                                ))}
                              </ul>
                            </details>
                          )}
                        </div>
                      )}
                    </div>
                    <div className="project-list__actions">
                      {/* ACC-12: each row's buttons name their project. */}
                      <button type="button" aria-label={`Abrir ${project.name}`} onClick={() => { if (!disabled) onOpen(project.id); }} aria-disabled={disabled || undefined} aria-describedby={busyDescribedBy(disabled)}>Abrir</button>
                      <button type="button" aria-label={`Eliminar ${project.name}`} className="project-list__delete" onClick={() => onDeleteRequest(project)} disabled={disabled}>Eliminar</button>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </details>
      )}

      {!datasetFileName && catalog.kind === "ready" && projects.length === 0 && (
        <p className="projects__empty">Todavía no hay proyectos guardados. Carga un archivo para empezar.</p>
      )}

      {operation.kind === "working" && (
        <div className="notice projects__operation">
          <p role="status">{operationMessage}</p>
          {operation.operation === "delete" && onCancelDeleteOperation && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelDeleteOperation}
              disabled={deleteCancellationPending}
            >
              {deleteCancellationPending ? "Cancelando…" : "Cancelar eliminación"}
            </button>
          )}
          {operation.operation === "save" && onCancelSave && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelSave}
              disabled={saveCancellationPending}
            >
              {saveCancellationPending ? "Cancelando…" : "Cancelar guardado"}
            </button>
          )}
          {operation.operation === "open" && onCancelOpen && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelOpen}
              disabled={openCancellationPending}
            >
              {openCancellationPending ? "Cancelando…" : "Cancelar apertura"}
            </button>
          )}
          {operation.operation === "restore" && onCancelRestore && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelRestore}
              disabled={restoreCancellationPending}
            >
              {restoreCancellationPending ? "Cancelando…" : "Cancelar restauración"}
            </button>
          )}
        </div>
      )}
      {operation.kind === "success" && <p ref={resultRef} tabIndex={-1} className="notice notice--success" role="status">{operation.message}</p>}
      {operation.kind === "error" && <p ref={resultRef} tabIndex={-1} className="notice notice--error" role="alert">{operation.message}</p>}

      {deletion.kind === "confirming" && (
        <ModalDialog
          role="alertdialog"
          labelledBy="delete-project-title"
          describedBy="delete-project-description"
          onDismiss={onDeleteCancel}
        >
          <p className="eyebrow">Confirmación requerida</p>
          <h3 id="delete-project-title">Eliminar “{deletion.project.name}”</h3>
          <p id="delete-project-description">Se borrarán el dataset, el perfil y el historial persistentes. El dataset abierto en memoria no se descartará.</p>
          <div className="sheet-dialog__actions">
            <button type="button" className="secondary-action" onClick={onDeleteCancel} disabled={disabled} aria-describedby={busyDescribedBy(disabled)}>Cancelar</button>
            <button type="button" className="danger-action" onClick={onDeleteConfirm} disabled={disabled} aria-describedby={busyDescribedBy(disabled)}>Eliminar proyecto</button>
          </div>
        </ModalDialog>
      )}

      {versionToRestore && activeProject && (
        <ModalDialog
          role="alertdialog"
          labelledBy="restore-project-version-title"
          describedBy="restore-project-version-description"
          onDismiss={() => setVersionToRestore(null)}
        >
          <p className="eyebrow">Restauración segura</p>
          <h3 id="restore-project-version-title">Restaurar versión anterior</h3>
          <p id="restore-project-version-description">
            La versión actual quedará guardada como una versión anterior antes de restaurar la del {projectDate(versionToRestore.createdAt)}.
          </p>
          <div className="sheet-dialog__actions">
            <button type="button" className="secondary-action" onClick={() => setVersionToRestore(null)} disabled={disabled} aria-describedby={busyDescribedBy(disabled)}>Cancelar</button>
            <button
              type="button"
              className="primary-action"
              disabled={disabled}
              aria-describedby={busyDescribedBy(disabled)}
              onClick={() => {
                onRestore(activeProject.id, versionToRestore.id);
                setVersionToRestore(null);
              }}
            >
              Restaurar versión
            </button>
          </div>
        </ModalDialog>
      )}
    </section>
  );
}

function formatProjectStorage(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes) || bytes < 0) {
    return "tamaño no disponible";
  }
  return formatBytes(bytes);
}
