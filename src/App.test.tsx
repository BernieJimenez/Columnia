import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { localeText } from "./test/localeText";

import { App } from "./App";
import * as bridge from "./bridge";
import { OPERATION_CANCELLED_MESSAGE } from "./bridge/cancellation";
import type {
  DatasetPreview,
  DatasetProfile,
  DelimitedHeaderReview,
  HistoryState,
  ProjectSummary,
  RemoteExportPreflight,
  ReportDesign,
  ReusableTask,
  ReusableTaskSummary,
  SavedRecipe,
} from "./bridge";

const headerConfirmationTimers = new Set<number>();

// QA-05: Tauri events reach the handlers that App registers.
const tauriEvents = vi.hoisted(() => ({ handlers: new Map<string, () => void>() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: () => void) => {
    tauriEvents.handlers.set(name, handler);
    return () => tauriEvents.handlers.delete(name);
  }),
}));

// ARQ-03: a test can make Preparar throw while rendering.
const prepareFailure = vi.hoisted(() => ({ throwOnRender: false }));
vi.mock("./features/prepare/PreparePhase", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./features/prepare/PreparePhase")>();
  return {
    ...actual,
    PreparePhase: (props: Parameters<typeof actual.PreparePhase>[0]) => {
      if (prepareFailure.throwOnRender) throw new Error("fallo forzado en Preparar");
      return actual.PreparePhase(props);
    },
  };
});

// The projects panel of Cargar loads on demand; a test can hold it loading.
const projectsPanelGate = vi.hoisted(() => ({ suspend: false }));
vi.mock("./features/load/secondaryPanels", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./features/load/secondaryPanels")>();
  const pending = new Promise<never>(() => undefined);
  const LazyProjectsPanel = (props: React.ComponentProps<typeof actual.LazyProjectsPanel>) => {
    if (projectsPanelGate.suspend) throw pending;
    return <actual.LazyProjectsPanel {...props} />;
  };
  return { ...actual, LazyProjectsPanel };
});

function historyState(overrides: Partial<HistoryState> = {}): HistoryState {
  return {
    canUndo: true, canRedo: false, currentIndex: 1, entryCount: 2,
    entries: [{ id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: false }, { id: "history-test-1", index: 1, label: "Cambio", isCurrent: true }],
    snapshotsEnabled: true, degradedReason: null, maxEntries: 12, diskBytes: 100,
    diskBudgetBytes: 1024, ...overrides,
  };
}

function resourceEstimate(fileSizeBytes: number, processingPath: "inMemory" | "sourceBacked" = "inMemory") {
  return {
    processingPath,
    estimatedMaterializationRamBytes: fileSizeBytes * 4 + 256 * 1024 * 1024,
    estimatedTemporaryDiskBytes: processingPath === "sourceBacked" ? null : fileSizeBytes,
  } as const;
}

afterEach(() => {
  for (const timer of headerConfirmationTimers) window.clearInterval(timer);
  headerConfirmationTimers.clear();
  cleanup();
  vi.restoreAllMocks();
  Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
});

function defaultDelimitedHeaderReview(): DelimitedHeaderReview {
  return {
    delimiter: ",",
    firstRow: {
      headerMode: "firstRow",
      columns: [{ name: "value", dataType: "String" }],
      rows: [["sample"]],
      includesFirstRow: false,
      sampleTruncated: false,
    },
    generated: {
      headerMode: "generated",
      columns: [{ name: "column_1", dataType: "String" }],
      rows: [["value"], ["sample"]],
      includesFirstRow: true,
      sampleTruncated: false,
    },
  };
}

/** Two columns with their names: nothing in it is doubtful. */
function clearHeaderReview(): DelimitedHeaderReview {
  const review = defaultDelimitedHeaderReview();
  return {
    ...review,
    firstRow: {
      ...review.firstRow,
      columns: [{ name: "Provincia", dataType: "String" }, { name: "Población", dataType: "String" }],
      rows: [["Ávila", "57000"]],
    },
    generated: { ...review.generated, rows: [["Provincia", "Población"], ["Ávila", "57000"]] },
  };
}

beforeEach(() => {
  // Without a simulation the proposal keeps the profile estimate (FUN-12);
  // in these tests the engine call would never answer.
  vi.spyOn(bridge, "previewSafeCorrections").mockRejectedValue(new Error("Sin simulación en las pruebas."));
  vi.spyOn(bridge, "previewDelimitedHeaderReview").mockResolvedValue(defaultDelimitedHeaderReview());
  vi.spyOn(bridge, "previewDatasetSelection").mockImplementation(
    async (_selectionId, _sheetId, _headerMode, expectedProfile) => ({
      rowCount: 1,
      columns: expectedProfile?.schema ?? [{ name: "value", dataType: "String" }],
      schemaMismatch: null,
    }),
  );
});

function renderAppWithHeaderConfirmation() {
  const view = render(<App />);
  const timer = window.setInterval(() => {
    const button = [...document.querySelectorAll<HTMLButtonElement>("button")].find((candidate) =>
      candidate.textContent?.trim() === "Revisar esquema" ||
      candidate.textContent?.trim() === "Cargar archivo" ||
      candidate.textContent?.trim() === "Cargar tabla",
    );
    const action = button?.textContent?.trim();
    if (!button || !action || button.disabled || button.dataset.testAutoConfirm === action) return;
    button.dataset.testAutoConfirm = action;
    act(() => fireEvent.click(button));
  }, 10);
  headerConfirmationTimers.add(timer);
  return view;
}
/** The proposal of Limpiar is ready: the quality analysis finished. */
function findProposal() {
  return screen.findByRole("heading", { name: /por corregir$|^Tus datos ya están limpios$|^Nada que corregir/ });
}

/** A tool of Limpiar, opened from «Más». */
function openTool(name: string) {
  fireEvent.click(screen.getByRole("button", { name }));
}

/** The same, once the change in progress ends: «Más» is blocked meanwhile. */
async function openToolWhenIdle(name: string) {
  await waitFor(() => expect(screen.getByRole("button", { name })).not.toHaveAttribute("aria-disabled"));
  openTool(name);
}

/**
 * Opens the file picker once Columnia accepts it: while the app starts or
 * finishes an operation the button is aria-disabled and ignores the click.
 */
async function chooseFile(name: "Elegir archivo" | "Elegir otro archivo") {
  await waitFor(() => expect(screen.getByRole("button", { name })).not.toHaveAttribute("aria-disabled"));
  fireEvent.click(screen.getByRole("button", { name }));
}

function openHistory() {
  openTool("Historial");
  return screen.getByRole("complementary", { name: "Historial de cambios" });
}

/** «Datos y análisis» from «Más», on the tab with the figures of the analysis. */
async function openQualityAndAnalyze() {
  await switchPhase("Datos y análisis");
  fireEvent.click(screen.getByRole("tab", { name: "Diagnóstico" }));
  await screen.findByText("Estado de los datos");
}

async function switchPhase(label: "Cargar" | "Limpiar" | "Datos y análisis" | "Entregar") {
  const stageHeading: Record<typeof label, RegExp> = {
    Cargar: /^(Abre tus datos|Datos listos para continuar)$/,
    Limpiar: /^Limpia tus datos$/,
    "Datos y análisis": /^Datos y análisis$/,
    Entregar: /^Guarda una copia$/,
  };
  const phaseButton = await screen.findByRole("button", { name: label });
  await waitFor(() => {
    expect(phaseButton).toBeEnabled();
    if (label !== "Cargar") expect(phaseButton).not.toHaveAttribute("aria-disabled", "true");
  });
  fireEvent.click(screen.getByRole("button", { name: label }));
  await waitFor(() => expect(screen.getByRole("region", { name: `Etapa ${label}` })).toBeInTheDocument());
  await screen.findByRole("heading", { name: stageHeading[label] });
}

/**
 * Compares in «Datos y análisis» by `id` and goes on with «Combinar en Limpiar»:
 * joining, consolidating and resolving conflicts live in Limpiar.
 */
async function compareAndCombineInPrepare() {
  await switchPhase("Datos y análisis");
  fireEvent.click(await screen.findByText("Comparar con otro archivo", { selector: "summary span" }));
  const setup = screen.getByRole("region", { name: "Elige la clave y el otro archivo" });
  fireEvent.click(within(setup).getByRole("checkbox", { name: /id/ }));
  fireEvent.click(within(setup).getByRole("button", { name: "Comparar con otro archivo" }));
  fireEvent.click(await screen.findByRole("button", { name: "Combinar en Limpiar" }));
  await screen.findByRole("heading", { name: "Limpia tus datos" });
  return screen.findByRole("region", { name: "Combinar con otro archivo" });
}

function mockDatasetLoad(dataset: DatasetPreview) {
  vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState());
  if (!vi.isMockFunction(bridge.getDatasetProfile)) {
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: dataset.rowCount,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [],
    });
  }
  vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
    selectionId: "selection-test",
    fileName: dataset.fileName,
    fileSizeBytes: dataset.fileSizeBytes,
    format: "csv",
    sheets: [],
    defaultSheetId: null,
    isCompressedContainer: false,
    resourceEstimate: resourceEstimate(dataset.fileSizeBytes),
  });
  return vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue(dataset);
}

function reusableTaskFixture() {
  const task: ReusableTask = {
    version: 1,
    name: "Cierre recurrente",
    importProfile: {
      version: 1,
      format: "csv",
      headerMode: "firstRow",
      dateConvention: "dmy",
      numberConvention: "commaDecimalDotGrouping",
      schema: [{ name: "id", dataType: "Int64" }],
    },
    recipe: {
      version: 1,
      name: "Renombrar id",
      savedAt: "2026-09-01T10:00:00Z",
      recipe: {
        renames: [{ from: "id", to: "id_limpio" }],
        casts: [], dateParses: [], filters: [], calculatedColumn: null,
        findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
        outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
      },
    },
    qualityRules: [{ column: "id", kind: "not_null", maxInvalid: 0 }],
    outputFormat: "json",
    privacyMode: "mask",
  };
  const summary: ReusableTaskSummary = {
    id: "task-recurring",
    name: task.name,
    createdAt: "2026-09-01T10:00:00Z",
    updatedAt: "2026-09-01T10:00:00Z",
    inputColumnCount: 1,
    hasRecipe: true,
    qualityRuleCount: 1,
    outputFormat: "json",
  };
  return { task, summary };
}

async function prepareReusableTaskBeforeImport(task: ReusableTask, summary: ReusableTaskSummary) {
  vi.spyOn(bridge, "listReusableTasks").mockResolvedValue([summary]);
  vi.spyOn(bridge, "openReusableTask").mockResolvedValue(task);
  renderAppWithHeaderConfirmation();
  fireEvent.click(await screen.findByText("Reutilizar una tarea"));
  await screen.findByLabelText("Tarea guardada");
  fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: summary.id } });
  await screen.findByText("Configuración que se reutilizará");
  fireEvent.click(screen.getByRole("button", { name: "Usar en la próxima importación" }));
  expect(await screen.findByText(/La tarea “Cierre recurrente” se usará en la próxima importación/)).toBeInTheDocument();
  expect(screen.getByText(/Tus datos no cambian hasta que pulses «Aplicar»/)).toBeInTheDocument();
  await chooseFile("Elegir archivo");
}

function applyProposalWithColumnNames() {
  fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
  while (screen.queryByRole("button", { name: "Siguiente" })) {
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
  }
  fireEvent.click(screen.getByRole("radio", { name: "Sí, normalizar" }));
  fireEvent.click(screen.getByRole("button", { name: "Aplicar" }));
}

describe("App", () => {
  it("solo dice «Motor local listo» cuando el motor respondió (COD-05)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    let answer!: (info: { name: string; version: string; platform: string }) => void;
    vi.spyOn(bridge, "getAppInfo").mockReturnValue(new Promise((resolve) => { answer = resolve; }));
    const listProjects = vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [] } as never);
    render(<App />);
    expect(screen.getByText("Conectando con el motor local…")).toBeInTheDocument();
    expect(screen.queryByText("Motor local listo")).not.toBeInTheDocument();
    // The project catalog does not wait for the engine: both go out together.
    await waitFor(() => expect(listProjects).toHaveBeenCalled());
    await act(async () => answer({ name: "Columnia", version: "0.26.0", platform: "windows" }));
    expect(await screen.findByText("Motor local listo")).toBeInTheDocument();
  });

  it("abre en Limpiar y lo marca como hecho al continuar a Entregar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    mockDatasetLoad({
      fileName: "revisar.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    // The action appears after the quality analysis; under a loaded suite it can take over 1 s.
    await findProposal();

    // One way forward in the footer, and no «Volver»: the steps are in the sidebar.
    const actions = screen.getByLabelText("Navegación entre etapas");
    expect(within(actions).getAllByRole("button")).toHaveLength(1);
    fireEvent.click(within(actions).getByRole("button", { name: "Continuar a Entregar" }));
    expect(screen.getByRole("button", { name: "Entregar" })).toHaveAttribute("aria-current", "step");
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-description", "Completada");
  });

  it("al cargar abre Limpiar, y aplicar la propuesta lo marca como hecho", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const original: DatasetPreview = {
      fileName: "clientes.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "city", dataType: "String" }],
      rows: [[" Bogot\u00e1 "]],
    };
    mockDatasetLoad(original);
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: { ...original, rows: [["Bogot\u00e1"]] },
      affectedRowCount: 1,
      changedCellCount: 1,
      removedRowCount: 0,
      renamedColumnCount: 0,
      renames: [],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    expect(screen.getByRole("button", { name: "Limpiar" })).not.toHaveAttribute("aria-description", "Completada");

    await switchPhase("Limpiar");
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ }));
    expect(await screen.findByText("Propuesta aplicada: 1 celda actualizada.")).toBeInTheDocument();

    expect(screen.getByRole("button", { name: "Cargar" })).toHaveAttribute("aria-description", "Completada");
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-description", "Completada");
  });

  it("propone en Entregar las reglas de los datos limpios, no las de antes de limpiar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "ciudad", dataType: "String" }, { name: "estado", dataType: "String" }],
      rows: [[" Cali ", "activo"], ["Lima", "N/A"]],
    };
    const profile = (emptyStates: number) => ({
      rowCount: 2, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0,
      columns: [
        { name: "ciudad", dataType: "String", nullCount: 0, completenessPercentage: 100, uniqueCount: 2, privacySignal: null, untrimmedCount: 1 - emptyStates },
        { name: "estado", dataType: "String", nullCount: emptyStates, completenessPercentage: 100 - 50 * emptyStates, uniqueCount: 1, privacySignal: null, sentinelCount: 1 - emptyStates },
      ],
    }) as unknown as DatasetProfile;
    mockDatasetLoad(original);
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValueOnce(profile(0)).mockResolvedValue(profile(1));
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: { ...original, rows: [["Cali", "activo"], ["Lima", null]] },
      affectedRowCount: 2, changedCellCount: 2, removedRowCount: 0, renamedColumnCount: 0,
      renames: [], typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
    });
    const validate = vi.spyOn(bridge, "validateQualityRules").mockRejectedValue(new Error("fin de la prueba"));

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    await switchPhase("Limpiar");
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ }));
    await screen.findAllByText(/^1 nulo en 1 columna/);
    await switchPhase("Entregar");
    fireEvent.click(await screen.findByRole("button", { name: "Validar y exportar CSV para Excel" }));
    await waitFor(() => expect(validate).toHaveBeenCalled());
    expect(validate.mock.calls[0]?.[0]).toEqual([{ column: "ciudad", kind: "not_null", maxInvalid: 0 }]);
  });

  it("pide confirmar antes de sustituir un dataset con cambios sin guardar (FUN-09)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const unsaved = vi.spyOn(bridge, "setUnsavedWork").mockResolvedValue(undefined);
    const original: DatasetPreview = {
      fileName: "clientes.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "city", dataType: "String" }],
      rows: [[" Bogotá "]],
    };
    mockDatasetLoad(original);
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: { ...original, rows: [["Bogotá"]] },
      affectedRowCount: 1,
      changedCellCount: 1,
      removedRowCount: 0,
      renamedColumnCount: 0,
      renames: [],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    await switchPhase("Limpiar");
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ }));
    expect(await screen.findByText("Propuesta aplicada: 1 celda actualizada.")).toBeInTheDocument();
    await waitFor(() => expect(unsaved).toHaveBeenLastCalledWith(true));

    const pick = vi.mocked(bridge.pickDatasetSource);
    const picks = pick.mock.calls.length;
    await switchPhase("Cargar");
    await chooseFile("Elegir otro archivo");
    const dialog = await screen.findByRole("alertdialog", { name: "Cambios sin guardar" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(pick.mock.calls.length).toBe(picks);

    // Esc also leaves the work as it was.
    await chooseFile("Elegir otro archivo");
    fireEvent.keyDown(await screen.findByRole("alertdialog", { name: "Cambios sin guardar" }), { key: "Escape" });
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(pick.mock.calls.length).toBe(picks);

    await chooseFile("Elegir otro archivo");
    fireEvent.click(screen.getByRole("button", { name: "Continuar sin guardar" }));
    await waitFor(() => expect(pick.mock.calls.length).toBe(picks + 1));
  });

  describe("trabajo sin guardar en un proyecto abierto", () => {
    /** The dataset saved as a project, in Preparar. */
    async function openSavedProject() {
      Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
      vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
      const unsaved = vi.spyOn(bridge, "setUnsavedWork").mockResolvedValue(undefined);
      const original: DatasetPreview = {
        fileName: "clientes.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
        columns: [{ name: "city", dataType: "String" }], rows: [[" Bogotá "]],
      };
      const project: ProjectSummary = {
        id: "project-1", name: "clientes", datasetFileName: original.fileName, rowCount: 1, columnCount: 1,
        createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
      };
      mockDatasetLoad(original);
      vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
        dataset: { ...original, rows: [["Bogotá"]] },
        affectedRowCount: 1, changedCellCount: 1, removedRowCount: 0, renamedColumnCount: 0, renames: [],
        typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
      });
      vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [project], recoveryCandidate: null });
      vi.spyOn(bridge, "listProjectVersions").mockResolvedValue([{
        id: 7, createdAt: "2026-08-20T10:00:00Z", datasetFileName: original.fileName, rowCount: 1, columnCount: 1, storageBytes: 10,
      }]);
      vi.spyOn(bridge, "saveProject").mockResolvedValue(project);
      vi.spyOn(bridge, "deleteProject").mockResolvedValue(undefined);
      const restore = vi.spyOn(bridge, "restoreProjectVersion").mockResolvedValue({
        project: { ...project, updatedAt: "2026-08-22T00:00:00Z" },
        dataset: original,
        workspace: { qualityRules: [], recipeDraft: null },
        profile: null,
      });
      // Every autosave waits until the test ends it.
      const saves: { resolve: (saved: ProjectSummary) => void; reject: (error: Error) => void }[] = [];
      vi.spyOn(bridge, "autosaveProject").mockImplementation(() => new Promise((resolve, reject) => {
        saves.push({ resolve, reject });
      }));
      const saveStatus = () => document.querySelector(".dataset-save__status")!;

      renderAppWithHeaderConfirmation();
      await chooseFile("Elegir archivo");
      await findProposal();
      await switchPhase("Limpiar");
      const save = screen.getByRole("button", { name: "Guardar proyecto" });
      await waitFor(() => expect(save).toBeEnabled());
      fireEvent.click(save);
      await waitFor(() => expect(saveStatus()).toHaveTextContent(/^(Los cambios se guardan solos|Guardado automático desactivado)$/));
      return { project, restore, saves, saveStatus, unsaved };
    }

    async function applyChange() {
      fireEvent.click(await screen.findByRole("button", { name: /^Aplicar \d+ cambios?$/ }));
      await screen.findByText("Propuesta aplicada: 1 celda actualizada.");
    }

    async function openProjectsPanel() {
      await switchPhase("Cargar");
      fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    }

    it("un cambio sigue sin guardar mientras su autoguardado espera, corre o se cancela", async () => {
      const { project, saves, saveStatus, unsaved } = await openSavedProject();
      await applyChange();
      expect(unsaved).toHaveBeenLastCalledWith(true);
      expect(saveStatus()).toHaveTextContent("Guardado pendiente");
      await waitFor(() => expect(saves).toHaveLength(1), { timeout: 3_000 });
      expect(saveStatus()).toHaveTextContent("Guardando…");
      expect(unsaved).toHaveBeenLastCalledWith(true);

      await act(async () => saves[0]!.reject(new Error(OPERATION_CANCELLED_MESSAGE)));
      expect(saveStatus()).toHaveTextContent("Guardado cancelado");
      expect(unsaved).toHaveBeenLastCalledWith(true);

      vi.mocked(bridge.saveProject).mockResolvedValue({ ...project, updatedAt: "2026-08-22T00:00:00Z" });
      fireEvent.click(screen.getByRole("button", { name: "Guardar proyecto" }));
      await waitFor(() => expect(unsaved).toHaveBeenLastCalledWith(false));
      expect(saveStatus()).toHaveTextContent(/^Guardado a las/);
    }, 15_000);

    it("restaurar una versión pregunta antes de perder los cambios sin guardar", async () => {
      // Without autosave the change stays pending whatever the timing.
      window.localStorage.setItem("columnia.project.auto-save.project-1", "disabled");
      try {
        const { project, restore, unsaved } = await openSavedProject();
        await applyChange();
        await openProjectsPanel();
        const askToRestore = async () => {
          fireEvent.click(await screen.findByRole("button", { name: /^Restaurar versión del/ }));
          fireEvent.click(screen.getByRole("button", { name: "Restaurar versión" }));
          return screen.findByRole("alertdialog", { name: "Cambios sin guardar" });
        };
        fireEvent.click(within(await askToRestore()).getByRole("button", { name: "Cancelar" }));
        expect(restore).not.toHaveBeenCalled();
        fireEvent.click(within(await askToRestore()).getByRole("button", { name: "Continuar sin guardar" }));
        await waitFor(() => expect(restore).toHaveBeenCalledWith(project.id, 7));
        await waitFor(() => expect(unsaved).toHaveBeenLastCalledWith(false));
      } finally {
        window.localStorage.removeItem("columnia.project.auto-save.project-1");
      }
    }, 15_000);

    it("al eliminar el proyecto abierto, sus datos quedan sin guardar", async () => {
      const { saveStatus, unsaved } = await openSavedProject();
      expect(unsaved).not.toHaveBeenCalledWith(true);
      await openProjectsPanel();
      const remove = await screen.findByRole("button", { name: "Eliminar clientes" });
      await waitFor(() => expect(remove).toBeEnabled());
      fireEvent.click(remove);
      fireEvent.click(screen.getByRole("button", { name: "Eliminar proyecto" }));
      await waitFor(() => expect(unsaved).toHaveBeenLastCalledWith(true));
      expect(saveStatus()).toHaveTextContent("Sin guardar");
    }, 15_000);
  });

  it("muestra un mensaje si una etapa falla al dibujarse y deja seguir trabajando (ARQ-03)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    mockDatasetLoad({
      fileName: "clientes.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "city", dataType: "String" }], rows: [["Moca"]],
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByRole("heading", { name: "Limpia tus datos" });

    prepareFailure.throwOnRender = true;
    try {
      fireEvent.click(screen.getByRole("button", { name: "Limpiar" }));
      const alert = await screen.findByRole("alert", { name: "Esta etapa tuvo un error inesperado" });
      expect(alert).toHaveTextContent("fallo forzado en Preparar");
      expect(screen.getByRole("navigation")).toBeInTheDocument();
    } finally {
      prepareFailure.throwOnRender = false;
    }
    await switchPhase("Datos y análisis");
    expect(screen.queryByRole("alert", { name: "Esta etapa tuvo un error inesperado" })).not.toBeInTheDocument();
  });

  it("inspecciona un archivo arrastrado a la ventana (QA-05)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "arrastrado.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "String" }], rows: [["1"]],
    });
    const dropped = vi.spyOn(bridge, "inspectDroppedDataset").mockResolvedValue({
      selectionId: "selection-drop",
      fileName: "arrastrado.csv",
      fileSizeBytes: 64,
      format: "csv",
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: resourceEstimate(64),
    });
    renderAppWithHeaderConfirmation();
    await waitFor(() => expect(tauriEvents.handlers.has("columnia://dataset-drop")).toBe(true));

    act(() => tauriEvents.handlers.get("columnia://dataset-drop")?.());

    await waitFor(() => expect(dropped).toHaveBeenCalledOnce());
    expect(await screen.findByText("arrastrado.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
  });

  it("ver los gráficos no marca Limpiar como hecho y se vuelve desde el pie", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    mockDatasetLoad({
      fileName: "navegacion.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    expect(screen.getByRole("button", { name: "Cargar" })).toHaveAttribute("aria-description", "Completada");

    fireEvent.click(screen.getByRole("button", { name: "Gráficos" }));
    expect(screen.getByRole("region", { name: "Etapa Gráficos" })).toBeInTheDocument();
    // The view belongs to Limpiar, which stays marked as the current step.
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    expect(screen.getByRole("button", { name: "Limpiar" })).not.toHaveAttribute("aria-description", "Completada");
    fireEvent.click(screen.getByRole("button", { name: "Volver a Limpiar" }));
    expect(await findProposal()).toBeInTheDocument();
  });

  it("aplica una tarea compatible a la preparación sin ejecutar transformaciones sobre las filas", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const task: ReusableTask = {
      version: 1,
      name: "Cierre semanal",
      importProfile: {
        version: 1,
        format: "csv",
        headerMode: "firstRow",
        dateConvention: "unresolved",
        numberConvention: "unresolved",
        schema: [{ name: "id", dataType: "Int64" }],
      },
      recipe: {
        version: 1,
        name: "Renombrar id",
        savedAt: "2026-09-01T10:00:00Z",
        recipe: {
          renames: [{ from: "id", to: "id_limpio" }],
          casts: [{ column: "id", target: "integer" }], dateParses: [], filters: [], calculatedColumn: null,
          findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
          outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
        },
      },
      exceptionPolicy: {
        version: 1,
        baseline: "lexical",
        schema: [{ name: "id", dataType: "Int64" }],
        conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "review" }],
      },
      qualityRules: [{ column: "id", kind: "not_null", maxInvalid: 0 }],
      outputFormat: "json",
      privacyMode: "mask",
    };
    const taskSummary: ReusableTaskSummary = {
      id: "task-weekly",
      name: task.name,
      createdAt: "2026-09-01T10:00:00Z",
      updatedAt: "2026-09-01T10:00:00Z",
      inputColumnCount: 1,
      hasRecipe: true,
      qualityRuleCount: 1,
      outputFormat: "json",
    };
    const checkSchemaSpy = vi.spyOn(bridge, "checkReusableTaskSchema").mockResolvedValue({
      status: "ready", missingColumns: [], addedColumns: [], changedTypes: [], orderChanged: false,
    });
    vi.spyOn(bridge, "listReusableTasks").mockResolvedValue([taskSummary]);
    vi.spyOn(bridge, "openReusableTask").mockResolvedValue(task);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState({
      canUndo: false,
      currentIndex: 0,
      entryCount: 1,
      entries: [{ id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: true }],
    }));
    mockDatasetLoad({
      fileName: "entrada.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["10"]],
    });
    const applyRecipeSpy = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: {
        fileName: "entrada.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
        columns: [{ name: "id_limpio", dataType: "Int64" }], rows: [["10"]],
      },
      changed: true,
      renamedColumnCount: 1,
      convertedColumnCount: 0,
      parsedDateColumnCount: 0,
      removedRowCount: 0,
      calculatedColumnCount: 0,
      replacedCellCount: 0,
      droppedColumnCount: 0,
      splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0,
      groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    vi.spyOn(bridge, "saveReusableTask").mockResolvedValue(taskSummary);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByText("entrada.csv", { selector: ".dataset-bar__name" });
    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    fireEvent.click(screen.getByText("Reutilizar una tarea"));
    await screen.findByLabelText("Tarea guardada");
    fireEvent.change(screen.getByLabelText("Tarea guardada"), { target: { value: taskSummary.id } });
    await screen.findByText("El esquema es compatible. Puedes aplicar la configuración guardada.");
    expect(checkSchemaSpy).toHaveBeenCalledWith(taskSummary.id, [{ name: "id", dataType: "Int64" }]);
    fireEvent.change(screen.getByLabelText("Valores no interpretables en id"), { target: { value: "excludeRow" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar al archivo actual" }));
    await waitFor(() => expect(bridge.saveReusableTask).toHaveBeenCalledWith(
      taskSummary.id,
      expect.objectContaining({
        exceptionPolicy: expect.objectContaining({
          conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "excludeRow" }],
        }),
      }),
    ));

    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    openTool("Transformar columnas");
    expect(screen.getByRole("textbox", { name: "Nombre de la receta" })).toHaveValue("Renombrar id");
    expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue("id_limpio");
    expect(applyRecipeSpy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirmar y aplicar" }));
    await waitFor(() => expect(applyRecipeSpy).toHaveBeenCalledWith(
      expect.objectContaining({ casts: [{ column: "id", target: "integer" }] }),
      expect.objectContaining({
        conversions: [{ kind: "cast", column: "id", target: "integer", onInvalid: "excludeRow" }],
      }),
    ));

    await switchPhase("Entregar");
    expect(screen.getByText(/id: no admite valores nulos/)).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("json");
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toHaveValue("mask");

    await switchPhase("Datos y análisis");
    fireEvent.click(screen.getByRole("tab", { name: "Vista previa" }));
    expect(await screen.findByRole("cell", { name: "10" })).toBeInTheDocument();
    expect(applyRecipeSpy).toHaveBeenCalledOnce();
  });

  it("aplica la configuración no mutadora de una tarea compatible al importar, sin ejecutar su receta", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const { task, summary } = reusableTaskFixture();
    mockDatasetLoad({
      fileName: "cierre-nuevo.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["20"]],
    });
    const applyRecipeSpy = vi.spyOn(bridge, "applyTransformRecipe");

    await prepareReusableTaskBeforeImport(task, summary);
    await waitFor(() => expect(bridge.loadDatasetSelection).toHaveBeenCalledOnce());
    const importCall = vi.mocked(bridge.loadDatasetSelection).mock.calls[0];
    expect(importCall?.[4]).toEqual(task.importProfile);
    expect(importCall?.[5]).toBe(task.importProfile.dateConvention);
    expect(importCall?.[6]).toBe(task.importProfile.numberConvention);

    expect(screen.queryByRole("dialog", { name: "Revisa la configuración guardada" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    expect(applyRecipeSpy).not.toHaveBeenCalled();

    await screen.findByRole("heading", { name: "Limpia tus datos" });
    openTool("Transformar columnas");
    expect(screen.getByRole("textbox", { name: "Nombre de la receta" })).toHaveValue("Renombrar id");
    expect(applyRecipeSpy).not.toHaveBeenCalled();

    await switchPhase("Entregar");
    expect(screen.getByText(/id: no admite valores nulos/)).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("json");
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toHaveValue("mask");
  });

  it("una tarea trae marcada la limpieza, aplica con un clic y prepara su informe", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const { task: base, summary } = reusableTaskFixture();
    const design: ReportDesign = {
      template: "summary", metric: { kind: "rows" }, date: null, categories: ["ciudad"], otherMetrics: [], tableColumns: [], title: "Cierre", palette: "blue",
    };
    const task: ReusableTask = {
      ...base,
      importProfile: { ...base.importProfile, schema: [{ name: "id", dataType: "Int64" }, { name: "ciudad", dataType: "String" }] },
      outputFormat: "parquet",
      privacyMode: "none",
      cleaning: { accepted: [{ change: "duplicates", columns: [] }], declined: [], dateOrders: [], normalizeColumnNames: false, recipeFirst: false },
      reportDesign: design,
    };
    const data: DatasetPreview = {
      fileName: "enero.csv", fileSizeBytes: 32, rowCount: 3, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "ciudad", dataType: "String" }], rows: [["1", "a"], ["1", "a"], ["2", "b"]],
    };
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 3, duplicateRowCount: 1, nearDuplicateRowCount: 0, duplicatePercentage: 33, columns: [],
    });
    mockDatasetLoad(data);
    const clean = { ...data, rowCount: 2, rows: [["1", "a"], ["2", "b"]] };
    const corrections = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: clean, changedCellCount: 0, mergedCellCount: 0, removedRowCount: 1, renamedColumnCount: 0, typedColumnCount: 0,
      nullifiedCellCount: 0, datedColumnCount: 0, imputedCellCount: 0,
    } as unknown as Awaited<ReturnType<typeof bridge.applySafeCorrections>>);
    const recipe = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: { ...clean, columns: [{ name: "id_limpio", dataType: "Int64" }, { name: "ciudad", dataType: "String" }] },
      changed: true, renamedColumnCount: 1, convertedColumnCount: 0, parsedDateColumnCount: 0, removedRowCount: 0, calculatedColumnCount: 0,
      replacedCellCount: 0, droppedColumnCount: 0, splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0, groupCount: 0, aggregatedColumnCount: 0,
      collapsedRowCount: 0, normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    const preview = vi.spyOn(bridge, "getReportPreview").mockResolvedValue({ design, unavailable: null } as unknown as bridge.ReportPreview);

    await prepareReusableTaskBeforeImport(task, summary);
    expect(await screen.findByText("Marcado como en la tarea «Cierre recurrente».")).toBeInTheDocument();
    expect(screen.getByLabelText("Quitar 1 fila duplicada")).toBeChecked();
    expect(screen.getByLabelText("Aplicar la receta «Renombrar id»")).toBeChecked();
    expect(corrections).not.toHaveBeenCalled();
    expect(recipe).not.toHaveBeenCalled();
    expect(preview).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Aplicar 3 cambios" }));
    expect(await screen.findByRole("heading", { name: "Listo: cambios aplicados" })).toBeInTheDocument();
    expect(corrections).toHaveBeenCalledOnce();
    expect(recipe).toHaveBeenCalledOnce();

    await switchPhase("Entregar");
    expect(screen.getByRole("radio", { name: "Power BI" })).toBeChecked();
    expect(await screen.findByRole("button", { name: "Cambiar el diseño" })).toBeInTheDocument();
    expect(preview).toHaveBeenCalledExactlyOnceWith({ template: "summary", metric: { kind: "rows" }, categories: ["ciudad"] });

    // A project keeps both, so a task saved after opening it repeats the same.
    const saveProject = vi.spyOn(bridge, "saveProject").mockResolvedValue({
      id: "p1", name: "enero", datasetFileName: "enero.csv", rowCount: 2, columnCount: 2, createdAt: "2026-12-30T10:00:00Z", updatedAt: "2026-12-30T10:00:00Z",
    });
    fireEvent.click(screen.getByRole("button", { name: "Guardar proyecto" }));
    await waitFor(() => expect(saveProject).toHaveBeenCalled());
    expect(saveProject.mock.calls[0]).toContainEqual(expect.objectContaining({
      reportDesign: design,
      appliedSteps: [expect.objectContaining({ kind: "cleaning", undone: false }), expect.objectContaining({ kind: "recipe", undone: false })],
    }));

    // Saving again from here keeps the same decisions and the same report.
    const save = vi.spyOn(bridge, "saveReusableTask").mockResolvedValue(summary);
    await switchPhase("Cargar");
    fireEvent.click(await screen.findByText("Reutilizar una tarea"));
    fireEvent.change(await screen.findByLabelText("Guardar la configuración actual como tarea"), { target: { value: "Otra" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(save).toHaveBeenCalledWith(null, expect.objectContaining({
      name: "Otra", outputFormat: "parquet", reportDesign: design,
      cleaning: expect.objectContaining({ accepted: [{ change: "trim", columns: [] }, { change: "duplicates", columns: [] }], recipeFirst: false }),
    })));
  });

  it("ofrece la tarea guardada para las mismas columnas y la repite con un clic", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const { task, summary } = reusableTaskFixture();
    vi.spyOn(bridge, "listReusableTasks").mockResolvedValue([
      { ...summary, id: "otra", name: "Otra", inputColumnCount: 7 },
      { ...summary, id: "cambiada", name: "Cambiada" },
      summary,
    ]);
    const check = vi.spyOn(bridge, "checkReusableTaskSchema").mockImplementation(async (id) => ({
      status: id === summary.id ? "ready" : "review_required", missingColumns: [], addedColumns: [], changedTypes: [], orderChanged: false,
    }));
    const open = vi.spyOn(bridge, "openReusableTask").mockResolvedValue(task);
    mockDatasetLoad({
      fileName: "cierre-nuevo.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["20"]],
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    expect(await screen.findByText(/Tiene las columnas de tu tarea «Cierre recurrente»/)).toBeInTheDocument();
    expect(check.mock.calls.map(([id]) => id)).toEqual(["cambiada", summary.id]);
    expect(open).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Repetirla" }));
    expect(await screen.findByText("Marcado como en la tarea «Cierre recurrente».")).toBeInTheDocument();
    expect(screen.getByLabelText("Aplicar la receta «Renombrar id»")).toBeChecked();
    expect(screen.queryByText(/Tiene las columnas de tu tarea/)).not.toBeInTheDocument();
  });

  it("detecta un esquema incompatible en el preflight y carga sin aplicar el perfil guardado", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const { task, summary } = reusableTaskFixture();
    const loadSpy = mockDatasetLoad({
      fileName: "cierre-cambiado.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 2,
      columns: [
        { name: "identificador", dataType: "String" },
        { name: "importe", dataType: "Float64" },
      ],
      rows: [["20", "12.5"]],
    });
    vi.mocked(bridge.previewDatasetSelection).mockResolvedValueOnce({
      rowCount: 1,
      columns: [
        { name: "identificador", dataType: "String" },
        { name: "importe", dataType: "Float64" },
      ],
      schemaMismatch: {
        code: "importProfileSchemaMismatch",
        missingColumns: ["id"],
        addedColumns: ["identificador", "importe"],
        changedTypes: [{ column: "id", expected: "Int64", actual: "String" }],
      },
      // FUN-80: a marker kept a column as text.
      unconvertedColumns: [{ column: "importe", convention: "number", invalidCount: 1, example: "N/A" }],
    });

    await prepareReusableTaskBeforeImport(task, summary);

    const importDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de cierre-cambiado.csv" });
    expect(within(importDialog).getByRole("alert")).toHaveTextContent("El esquema no coincide con el perfil guardado");
    expect(within(importDialog).getByText("Columnas faltantes: id")).toBeInTheDocument();
    expect(within(importDialog).getByText("Columnas nuevas: identificador, importe")).toBeInTheDocument();
    expect(within(importDialog).getByText("Tipos distintos: id (Int64 → String)")).toBeInTheDocument();
    expect(within(importDialog).getByText(/importe: 1 valor no es un número \(por ejemplo, «N\/A»\)/)).toBeInTheDocument();
    expect(loadSpy).not.toHaveBeenCalled();

    fireEvent.click(within(importDialog).getByRole("button", { name: "Importar con esquema nuevo" }));
    const applicationReview = await screen.findByRole("dialog", { name: "Revisa la configuración guardada" });
    expect(applicationReview).toHaveTextContent("Confirmaste un esquema distinto");
    expect(loadSpy).toHaveBeenCalledWith(
      "selection-test",
      null,
      "firstRow",
      expect.any(Function),
      null,
      task.importProfile.dateConvention,
      task.importProfile.numberConvention,
    );
    fireEvent.click(within(applicationReview).getByRole("button", { name: "Seguir sin esos ajustes" }));
  });

  it("permite reintentar el preflight de esquema sin activar un dataset parcial", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const loadSpy = mockDatasetLoad({
      fileName: "reintento.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });
    vi.mocked(bridge.previewDatasetSelection)
      .mockRejectedValueOnce(new Error("lectura temporal fallida"))
      .mockResolvedValueOnce({
        rowCount: 1,
        columns: [{ name: "value", dataType: "String" }],
        schemaMismatch: null,
      });

    render(<App />);
    await chooseFile("Elegir archivo");
    const importDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de reintento.csv" });
    // The schema is reviewed on its own once the headers are read (UX-01).

    expect(await within(importDialog).findByRole("alert")).toHaveTextContent(
      "No se pudo revisar el esquema: lectura temporal fallida",
    );
    expect(loadSpy).not.toHaveBeenCalled();
    fireEvent.click(within(importDialog).getByRole("button", { name: "Reintentar esquema" }));
    fireEvent.click(await within(importDialog).findByRole("button", { name: "Cargar archivo" }));

    expect(await screen.findByText("reintento.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledOnce();
  });

  it("un Parquet sin dudas comprueba su esquema y se abre sin preguntar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const loadSpy = mockDatasetLoad({
      fileName: "ventas.parquet", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });
    vi.mocked(bridge.pickDatasetSource).mockResolvedValue({
      selectionId: "selection-test",
      fileName: "ventas.parquet",
      fileSizeBytes: 64,
      format: "parquet",
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: resourceEstimate(64),
    });
    vi.mocked(bridge.previewDatasetSelection).mockResolvedValue({
      rowCount: 1,
      columns: [{ name: "value", dataType: "String" }],
      schemaMismatch: null,
    });

    render(<App />);
    await chooseFile("Elegir archivo");
    expect(await screen.findByText("ventas.parquet", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(bridge.previewDatasetSelection).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledOnce();
  });

  describe("carga directa de un CSV", () => {
    const columns = [{ name: "id", dataType: "String" }, { name: "ciudad", dataType: "String" }];
    function openCsv(names: string[]) {
      Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
      vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.26.0", platform: "windows" });
      const load = mockDatasetLoad({
        fileName: "clientes.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 2, columns, rows: [["1", "Cali"]],
      });
      const named = names.map((name) => ({ name, dataType: "String" }));
      vi.mocked(bridge.previewDelimitedHeaderReview).mockResolvedValue({
        delimiter: ",",
        firstRow: { headerMode: "firstRow", columns: named, rows: [["1", "Cali"]], includesFirstRow: false, sampleTruncated: false },
        generated: {
          headerMode: "generated", columns: [{ name: "column_1", dataType: "String" }, { name: "column_2", dataType: "String" }],
          rows: [names, ["1", "Cali"]], includesFirstRow: true, sampleTruncated: false,
        },
      });
      vi.mocked(bridge.previewDatasetSelection).mockResolvedValue({ rowCount: 1, columns: named, schemaMismatch: null });
      render(<App />);
      return load;
    }

    it("sin dudas se abre sin preguntar, y «Corregir la lectura» vuelve a abrirlo con el diálogo", async () => {
      const load = openCsv(["id", "ciudad"]);
      await chooseFile("Elegir archivo");
      expect(await screen.findByText("Se abrió «clientes.csv» con la primera fila como encabezados.")).toBeInTheDocument();
      expect(load).toHaveBeenCalledOnce();
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

      fireEvent.click(screen.getByRole("button", { name: "Corregir la lectura" }));
      expect(await screen.findByRole("dialog", { name: "Revisar encabezados de clientes.csv" })).toBeInTheDocument();
      expect(load).toHaveBeenCalledOnce();
    });

    it("con un encabezado que parece un dato, pregunta antes de abrir", async () => {
      const load = openCsv(["1024", "ciudad"]);
      await chooseFile("Elegir archivo");
      expect(await screen.findByRole("dialog", { name: "Revisar encabezados de clientes.csv" })).toBeInTheDocument();
      expect(load).not.toHaveBeenCalled();
    });
  });

  it("recupera el selector tras un error nativo no tipado", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    vi.spyOn(bridge, "pickDatasetSource").mockRejectedValue("selector nativo no disponible");

    render(<App />);
    const selectDataset = await screen.findByRole("button", { name: "Elegir archivo" });
    fireEvent.click(selectDataset);
    await waitFor(() => expect(bridge.pickDatasetSource).toHaveBeenCalledOnce());
    await waitFor(() => expect(selectDataset).toBeEnabled());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("reintenta la muestra de encabezados después de un fallo nativo no tipado", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    mockDatasetLoad({
      fileName: "encabezados.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });
    vi.mocked(bridge.previewDelimitedHeaderReview)
      .mockRejectedValueOnce("muestra temporal fallida")
      .mockResolvedValueOnce(defaultDelimitedHeaderReview());

    render(<App />);
    await chooseFile("Elegir archivo");
    const importDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de encabezados.csv" });
    expect(await within(importDialog).findByRole("alert")).toHaveTextContent("muestra temporal fallida");

    fireEvent.click(within(importDialog).getByRole("button", { name: "Reintentar muestra" }));
    const retriedPreview = await within(importDialog).findByRole("region", { name: "Vista previa de la interpretación" });
    expect(within(retriedPreview).getByLabelText("Muestra importada")).toBeInTheDocument();
    expect(bridge.previewDelimitedHeaderReview).toHaveBeenCalledTimes(2);
  });

  it("propone convertir un CSV de Excel en Windows-1252 y solo convierte tras el clic (RV20)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    mockDatasetLoad({
      fileName: "excel_es_ansi.csv", fileSizeBytes: 149, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });
    vi.mocked(bridge.previewDelimitedHeaderReview)
      .mockRejectedValueOnce(new Error("__columnia_legacy_encoding__:windows-1252:Provincia;Población;Año"))
      .mockResolvedValueOnce(clearHeaderReview());
    const convert = vi.spyOn(bridge, "convertDatasetSelectionEncoding").mockResolvedValue({
      selectionId: "selection-test",
      fileName: "excel_es_ansi.csv",
      fileSizeBytes: 160,
      format: "csv",
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: resourceEstimate(160),
    });

    render(<App />);
    await chooseFile("Elegir archivo");
    const importDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de excel_es_ansi.csv" });
    const proposal = await within(importDialog).findByRole("region", { name: "Leer como Excel para Windows" });
    expect(proposal).toHaveTextContent("Provincia;Población;Año");
    expect(importDialog).not.toHaveTextContent("__columnia");
    expect(within(importDialog).queryByRole("button", { name: "Reintentar muestra" })).not.toBeInTheDocument();
    expect(convert).not.toHaveBeenCalled();

    fireEvent.click(within(proposal).getByRole("button", { name: "Convertir y continuar" }));
    // While converting, starting a schema review would cancel the conversion.
    expect(within(importDialog).getByRole("button", { name: "Convirtiendo…" })).toBeDisabled();
    expect(within(importDialog).getByRole("button", { name: /Revisar esquema|Reintentar esquema/ })).toBeDisabled();
    await waitFor(() => expect(convert).toHaveBeenCalledWith("selection-test"));
    // Nothing else is doubtful: it opens without a second dialog.
    await waitFor(() => expect(bridge.loadDatasetSelection).toHaveBeenCalledOnce());
    expect(importDialog).not.toBeInTheDocument();
    expect(bridge.previewDelimitedHeaderReview).toHaveBeenCalledTimes(2);
  });

  it("ofrece la conversión cuando el byte Windows-1252 aparece tras la muestra y bloquea el esquema mientras convierte", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    mockDatasetLoad({
      fileName: "ventas.csv", fileSizeBytes: 70_000, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });
    vi.mocked(bridge.previewDelimitedHeaderReview).mockResolvedValue(clearHeaderReview());
    vi.mocked(bridge.previewDatasetSelection).mockRejectedValueOnce(
      new Error("__columnia_legacy_encoding__:windows-1252:"),
    );
    let finishConversion: (value: Awaited<ReturnType<typeof bridge.convertDatasetSelectionEncoding>>) => void = () => undefined;
    const convert = vi.spyOn(bridge, "convertDatasetSelectionEncoding").mockReturnValue(
      new Promise((resolve) => { finishConversion = resolve; }),
    );

    render(<App />);
    await chooseFile("Elegir archivo");
    const importDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de ventas.csv" });
    const proposal = await within(importDialog).findByRole("region", { name: "Leer como Excel para Windows" });
    expect(importDialog).not.toHaveTextContent("__columnia");

    fireEvent.click(within(proposal).getByRole("button", { name: "Convertir y continuar" }));
    await waitFor(() => expect(convert).toHaveBeenCalledWith("selection-test"));
    expect(within(importDialog).getByRole("button", { name: "Reintentar esquema" })).toBeDisabled();
    finishConversion({
      selectionId: "selection-test", fileName: "ventas.csv", fileSizeBytes: 70_010, format: "csv",
      sheets: [], defaultSheetId: null, isCompressedContainer: false, resourceEstimate: resourceEstimate(70_010),
    });
    // The converted copy is reviewed on its own and, without doubts, it opens.
    await waitFor(() => expect(bridge.loadDatasetSelection).toHaveBeenCalledOnce());
    expect(importDialog).not.toBeInTheDocument();
  });

  it("avisa en Cargar si la sesión anterior se cerró de forma inesperada (DAT-01)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const status = vi.spyOn(bridge, "getSessionStatus").mockResolvedValue({ previousExitUnclean: true, setAsideCatalogs: [], recentCrashReports: 0 });

    const { unmount } = render(<App />);
    const notice = await screen.findByRole("region", { name: "La sesión anterior se cerró de forma inesperada" });
    expect(notice).toHaveTextContent("Lo que no estaba guardado se perdió.");
    // Cargar opens on the saved projects after an unclean exit.
    expect(screen.getByRole("radio", { name: /^Proyecto/ })).toBeChecked();
    fireEvent.click(within(notice).getByRole("button", { name: "Entendido" }));
    expect(screen.queryByRole("region", { name: "La sesión anterior se cerró de forma inesperada" })).not.toBeInTheDocument();
    unmount();

    status.mockResolvedValue({ previousExitUnclean: false, setAsideCatalogs: [], recentCrashReports: 0 });
    render(<App />);
    await screen.findByRole("button", { name: "Elegir archivo" });
    await waitFor(() => expect(status).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("region", { name: "La sesión anterior se cerró de forma inesperada" })).not.toBeInTheDocument();
  });

  it("dice en el aviso de cierre inesperado cuándo fue el último guardado (DAT-01)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    vi.spyOn(bridge, "getSessionStatus").mockResolvedValue({ previousExitUnclean: true, setAsideCatalogs: [], recentCrashReports: 0 });
    const saved = (id: string, name: string, updatedAt: string) => ({
      id, name, datasetFileName: "ventas.csv", rowCount: 1, columnCount: 1,
      createdAt: "2026-09-20T09:00:00Z", updatedAt,
    });
    const list = vi.spyOn(bridge, "listProjects").mockResolvedValue({
      projects: [saved("a", "Auditoría", "2026-09-26T11:16:00Z"), saved("b", "Ventas", "2026-09-26T15:40:00Z")],
      recoveryCandidate: null,
    });

    const { unmount } = render(<App />);
    const notice = await screen.findByRole("region", { name: "La sesión anterior se cerró de forma inesperada" });
    await waitFor(() => expect(notice).toHaveTextContent(/^.*Último guardado: .+ \(Ventas\), en «Proyecto guardado»\. Lo posterior se perdió/));
    unmount();

    list.mockResolvedValue({ projects: [], recoveryCandidate: null });
    render(<App />);
    const withoutProjects = await screen.findByRole("region", { name: "La sesión anterior se cerró de forma inesperada" });
    await waitFor(() => expect(withoutProjects).toHaveTextContent("No había proyectos guardados: esos cambios se perdieron."));
  });

  it("restaura el estado vacío si la carga falla con un error nativo no tipado", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const loadSpy = mockDatasetLoad({
      fileName: "fallida.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    }).mockRejectedValueOnce("lectura nativa fallida");

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");

    await waitFor(() => expect(loadSpy).toHaveBeenCalledOnce());
    await waitFor(() => expect(screen.getByRole("button", { name: "Elegir archivo" })).toBeEnabled());
    expect(screen.queryByText("fallida.csv", { selector: ".dataset-bar__name" })).not.toBeInTheDocument();
  });

  it("reutiliza un perfil CSV con encabezados generados, conserva la primera fila y no muestra otra confirmación", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const { task, summary } = reusableTaskFixture();
    const generatedProfile = {
      ...task.importProfile,
      headerMode: "generated" as const,
      schema: [{ name: "column_1", dataType: "String" }],
    };
    const generatedTask = { ...task, importProfile: generatedProfile };
    const loadSpy = mockDatasetLoad({
      fileName: "cierre-sin-encabezados.csv",
      fileSizeBytes: 32,
      rowCount: 2,
      columnCount: 1,
      columns: [{ name: "column_1", dataType: "String" }],
      rows: [["id"], ["001"]],
    });

    await prepareReusableTaskBeforeImport(generatedTask, summary);

    await waitFor(() => expect(loadSpy).toHaveBeenCalledOnce());
    expect(loadSpy).toHaveBeenCalledWith(
      "selection-test",
      null,
      "generated",
      expect.any(Function),
      generatedProfile,
      generatedProfile.dateConvention,
      generatedProfile.numberConvention,
    );
    expect(screen.queryByRole("dialog", { name: "Revisa la configuración guardada" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    await switchPhase("Datos y análisis");
    fireEvent.click(await screen.findByRole("tab", { name: "Vista previa" }));
    expect(await screen.findByRole("cell", { name: "id" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "001" })).toBeInTheDocument();
  });

  it("detiene el reuso ante un esquema distinto y requiere confirmación antes de importar o aplicar los ajustes", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const { task, summary } = reusableTaskFixture();
    const mismatch = {
      code: "importProfileSchemaMismatch",
      missingColumns: ["id"],
      addedColumns: ["identificador"],
      changedTypes: [],
    } as const;
    mockDatasetLoad({
      fileName: "cierre-cambiado.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "identificador", dataType: "String" }], rows: [["20"]],
    }).mockRejectedValueOnce(new Error(`__columnia_import_profile_mismatch__:${JSON.stringify(mismatch)}`));
    const loadSpy = vi.mocked(bridge.loadDatasetSelection);
    const applyRecipeSpy = vi.spyOn(bridge, "applyTransformRecipe");

    await prepareReusableTaskBeforeImport(task, summary);
    const mismatchDialog = await screen.findByRole("alertdialog", { name: "El esquema difiere del perfil guardado" });
    expect(within(mismatchDialog).getByText("Falta la columna “id”")).toBeInTheDocument();
    expect(within(mismatchDialog).getByText("Columna nueva “identificador”")).toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledOnce();
    expect(loadSpy.mock.calls[0]?.[4]).toEqual(task.importProfile);
    expect(applyRecipeSpy).not.toHaveBeenCalled();

    fireEvent.click(within(mismatchDialog).getByRole("button", { name: "Importar con esquema nuevo" }));
    const applicationReview = await screen.findByRole("dialog", { name: "Revisa la configuración guardada" });
    expect(applicationReview).toHaveTextContent("Confirmaste un esquema distinto");
    expect(applicationReview).toHaveTextContent("la interpretación predeterminada");
    expect(loadSpy).toHaveBeenCalledTimes(2);
    expect(loadSpy.mock.calls[1]?.[4]).toBeNull();
    expect(applyRecipeSpy).not.toHaveBeenCalled();

    fireEvent.click(within(applicationReview).getByRole("button", { name: "Seguir sin esos ajustes" }));
    await switchPhase("Entregar");
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("csv_excel");
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toHaveValue("none");
    expect(applyRecipeSpy).not.toHaveBeenCalled();
  });

  it("descarta de forma segura una selección cuyo perfil falla por cambio de esquema", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const { task, summary } = reusableTaskFixture();
    const mismatch = {
      code: "importProfileSchemaMismatch",
      missingColumns: ["id"],
      addedColumns: ["identificador"],
      changedTypes: [],
    } as const;
    mockDatasetLoad({
      fileName: "cierre-cancelado.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "identificador", dataType: "String" }], rows: [["20"]],
    }).mockRejectedValueOnce(new Error(`__columnia_import_profile_mismatch__:${JSON.stringify(mismatch)}`));
    const cancelSpy = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    const discardSpy = vi.spyOn(bridge, "discardDatasetSelection").mockResolvedValue(undefined);

    await prepareReusableTaskBeforeImport(task, summary);
    const mismatchDialog = await screen.findByRole("alertdialog", { name: "El esquema difiere del perfil guardado" });
    fireEvent.click(within(mismatchDialog).getByRole("button", { name: "Cancelar y conservar el archivo actual" }));

    await waitFor(() => expect(discardSpy).toHaveBeenCalledWith("selection-test"));
    expect(cancelSpy).toHaveBeenCalledWith("load");
    expect(screen.queryByRole("alertdialog", { name: "El esquema difiere del perfil guardado" })).not.toBeInTheDocument();
  });

  it("abre el diagnóstico local desde las preferencias tras una acción explícita", async () => {
    const saveDiagnostic = vi.spyOn(bridge, "saveDiagnosticReport");

    renderAppWithHeaderConfirmation();
    fireEvent.click(screen.getByText("Preferencias y recursos"));
    fireEvent.click(screen.getByRole("button", { name: "Crear informe de diagnóstico" }));

    expect(await screen.findByRole("dialog", { name: "Diagnóstico local revisable" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Crear vista previa" })).toBeDisabled();
    expect(saveDiagnostic).not.toHaveBeenCalled();
  });

  it("restaura reglas y borrador de un proyecto y refresca gates e historial", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.25.0", platform: "windows" });
    const project: ProjectSummary = {
      id: "project-1", name: "Ventas", datasetFileName: "ventas.csv", rowCount: 1, columnCount: 1,
      createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    const draft: SavedRecipe = {
      version: 1, name: "Renombrar total", savedAt: "2026-08-21T00:00:00Z",
      recipe: {
        renames: [{ from: "total", to: "importe" }], casts: [], dateParses: [], filters: [],
        calculatedColumn: null, findReplace: null, keepColumns: null, splitColumn: null,
        mergeColumns: null, outlierTreatments: [], groupSummary: null,
        contactNormalizations: [], textExtractions: [],
      },
    };
    const dataset: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }], rows: [["10"]],
    };
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [project], recoveryCandidate: null });
    vi.spyOn(bridge, "openProject").mockResolvedValue({
      project,
      dataset,
      workspace: {
        qualityRules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
        recipeDraft: draft,
        performanceProfile: "maximum",
      },
      profile: {
        rowCount: 1,
        duplicateRowCount: 0,
        nearDuplicateRowCount: 0,
        duplicatePercentage: 0,
        columns: [],
      },
    });
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
      selectionId: "external-selection", fileName: "externo.csv", fileSizeBytes: 64,
      format: "csv", sheets: [], defaultSheetId: null, isCompressedContainer: false,
      resourceEstimate: resourceEstimate(64),
    });
    vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue({
      fileName: "externo.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "otro", dataType: "String" }], rows: [["dato"]],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState({
      canUndo: false, entryCount: 1, currentIndex: 0,
      entries: [{ id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: true }],
    }));
    const profileSpy = vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 1,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [],
    });

    renderAppWithHeaderConfirmation();
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Abrir\b/ }));
    expect(await screen.findByText("ventas.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    expect(await findProposal()).toBeInTheDocument();
    await openQualityAndAnalyze();
    expect(screen.getByText(/de las celdas tienen dato/)).toBeInTheDocument();

    await switchPhase("Entregar");
    expect(screen.getByRole("radio", { name: /^Validar calidad/ })).toBeChecked();
    expect(screen.getByText("total: no admite valores nulos · no se permiten incumplimientos.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));
    expect(screen.getByRole("combobox", { name: "Columna regla 1" })).toHaveValue("total");
    expect(screen.queryByText("Contrato aprobado")).not.toBeInTheDocument();

    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    expect(screen.getByRole("textbox", { name: "Nombre de la receta" })).toHaveValue("Renombrar total");
    expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue("importe");
    expect(profileSpy).not.toHaveBeenCalled();

    await switchPhase("Cargar");
    await chooseFile("Elegir otro archivo");
    expect(await screen.findByText("externo.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(await findProposal()).toBeInTheDocument();
    fireEvent.click(screen.getByText("Preferencias y recursos"));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Modo de rendimiento" })).toHaveValue("balanced"));
    await switchPhase("Entregar");
    expect(screen.getByRole("radio", { name: /^Validar calidad/ })).not.toBeChecked();
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    expect(screen.getByRole("textbox", { name: "Nombre de la receta" })).toHaveValue("Mi receta");
    expect(screen.getByRole("combobox", { name: "Columna para renombrar 1" })).toHaveValue("");
    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    expect(screen.getByRole("button", { name: "Guardar proyecto nuevo" })).toBeInTheDocument();
  });

  it("una importación parcial de una base de datos queda dicha en la barra y en Entregar, se guarda con el proyecto y se olvida al cargar otro dataset (AUD-061)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.49.0", platform: "windows" });
    vi.spyOn(bridge, "listDatabaseDrivers").mockResolvedValue(["ODBC Driver 18 for SQL Server"]);
    vi.spyOn(bridge, "listDatabaseTables").mockResolvedValue([{ schema: "dbo", name: "Ventas", isView: false }]);
    const dataset: DatasetPreview = {
      fileName: "dbo.Ventas.parquet", fileSizeBytes: 2048, rowCount: 3, columnCount: 1,
      columns: [{ name: "Notas", dataType: "String" }], rows: [["a"]],
    };
    const loadSpy = mockDatasetLoad(dataset);
    vi.spyOn(bridge, "importDatabaseTable").mockResolvedValue({
      inspection: {
        selectionId: "database-selection", fileName: dataset.fileName, fileSizeBytes: dataset.fileSizeBytes,
        format: "parquet", sheets: [], defaultSheetId: null, isCompressedContainer: false,
        resourceEstimate: resourceEstimate(dataset.fileSizeBytes),
      },
      rowsImported: 100_000,
      moreRowsAvailable: true,
      truncatedColumns: ["Notas"],
      replacedColumns: [],
    });
    const project: ProjectSummary = {
      id: "project-origin", name: "Ventas parcial", datasetFileName: dataset.fileName,
      rowCount: dataset.rowCount, columnCount: dataset.columnCount,
      createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    const saveSpy = vi.spyOn(bridge, "saveProject").mockResolvedValue(project);
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [project], recoveryCandidate: null });

    renderAppWithHeaderConfirmation();
    fireEvent.click(await screen.findByRole("radio", { name: /^Base de datos/ }));
    await screen.findByText(/^Controlador: /);
    fireEvent.change(screen.getByLabelText("Servidor"), { target: { value: "localhost" } });
    fireEvent.change(screen.getByLabelText("Base de datos"), { target: { value: "VentasRetail" } });
    fireEvent.click(screen.getByRole("button", { name: "Ver tablas" }));
    fireEvent.click(await screen.findByRole("button", { name: "Leer dbo.Ventas" }));

    expect(await screen.findByText("dbo.Ventas.parquet", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    const notice = await screen.findByText(/^Parte de la tabla:/);
    expect(notice).toHaveClass("dataset-bar__origin");
    expect(notice).toHaveTextContent(`primeras ${(100_000).toLocaleString("es-ES")} filas de dbo.Ventas`);

    await switchPhase("Entregar");
    const summary = screen.getByRole("heading", { name: "Vas a exportar" }).closest("section")!;
    expect(within(summary).getByText("Origen").nextElementSibling)
      .toHaveTextContent(`primeras ${(100_000).toLocaleString("es-ES")} filas de dbo.Ventas`);
    expect(within(summary).getByText("Columnas con textos recortados").nextElementSibling).toHaveTextContent("Notas");

    await switchPhase("Cargar");
    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(screen.getByText("Guardar y administrar proyectos"));
    fireEvent.change(await screen.findByRole("textbox", { name: "Nombre del proyecto" }), { target: { value: project.name } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar proyecto nuevo" }));
    await waitFor(() => expect(saveSpy).toHaveBeenCalled());
    expect(saveSpy.mock.calls[0]?.[2].importOrigin).toEqual({
      table: "dbo.Ventas",
      rowsImported: 100_000,
      partial: true,
      truncatedColumns: ["Notas"],
      replacedColumns: [],
    });

    // Another dataset (a file) is not that table: the notice goes away.
    fireEvent.click(screen.getByRole("radio", { name: /^Archivo/ }));
    await chooseFile("Elegir otro archivo");
    await waitFor(() => expect(loadSpy).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.queryByText(/^Parte de la tabla:/)).not.toBeInTheDocument());
    await switchPhase("Entregar");
    expect(screen.queryByText("Origen")).not.toBeInTheDocument();
  });

  it("un proyecto con origen de importación lo muestra al abrirlo y uno sin él sigue abriéndose igual (AUD-061)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.49.0", platform: "windows" });
    const project: ProjectSummary = {
      id: "project-1", name: "Ventas", datasetFileName: "ventas.csv", rowCount: 1, columnCount: 1,
      createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    const dataset: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }], rows: [["10"]],
    };
    const profile = { rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [] };
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [project], recoveryCandidate: null });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState());
    const openSpy = vi.spyOn(bridge, "openProject").mockResolvedValue({
      project,
      dataset,
      workspace: {
        qualityRules: [],
        recipeDraft: null,
        importOrigin: { table: "dbo.Ventas", rowsImported: 1_000, partial: true, truncatedColumns: ["Notas"], replacedColumns: ["Texto"] },
      },
      profile,
    });

    renderAppWithHeaderConfirmation();
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Abrir\b/ }));
    expect(await screen.findByText(/^Parte de la tabla:/)).toHaveTextContent(`primeras ${(1_000).toLocaleString("es-ES")} filas de dbo.Ventas`);
    await switchPhase("Entregar");
    const summary = screen.getByRole("heading", { name: "Vas a exportar" }).closest("section")!;
    expect(within(summary).getByText("Origen")).toBeInTheDocument();
    expect(within(summary).getByText("Columnas con caracteres sustituidos").nextElementSibling).toHaveTextContent("Texto");

    // The same project saved before AUD-061 has no origin and opens as before.
    openSpy.mockResolvedValue({ project, dataset, workspace: { qualityRules: [], recipeDraft: null }, profile });
    await switchPhase("Cargar");
    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Abrir\b/ }));
    await waitFor(() => expect(screen.queryByText(/^Parte de la tabla:/)).not.toBeInTheDocument());
  });

  it("guarda y confirma el borrado de un proyecto sin descartar el dataset", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.49.0", platform: "windows" });

    const dataset: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }], rows: [["10"], ["20"]],
    };
    const project: ProjectSummary = {
      id: "project-cycle", name: "Ventas durable", datasetFileName: dataset.fileName,
      rowCount: dataset.rowCount, columnCount: dataset.columnCount,
      createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    let catalog: ProjectSummary[] = [];
    const listSpy = vi.spyOn(bridge, "listProjects").mockImplementation(async () => ({ projects: catalog, recoveryCandidate: null }));
    const saveSpy = vi.spyOn(bridge, "saveProject").mockImplementation(async () => {
      catalog = [project];
      return project;
    });
    const deleteSpy = vi.spyOn(bridge, "deleteProject").mockImplementation(async () => {
      catalog = [];
    });
    mockDatasetLoad(dataset);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    expect(await screen.findByText("ventas.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));

    const projectName = await screen.findByRole("textbox", { name: "Nombre del proyecto" });
    fireEvent.change(projectName, { target: { value: project.name } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar proyecto nuevo" }));
    await waitFor(() => expect(saveSpy).toHaveBeenCalledWith(
      null,
      project.name,
      { qualityRules: [], recipeDraft: null, reviewTab: "diagnosis", previewOffset: 0, activePhase: "load", queryEngine: "polars", analysisSampleRows: 100_000, performanceProfile: "balanced", exportFormat: "csv_excel", privacyMode: "none", comparisonKeyColumns: [], joinType: "inner", importProfile: { version: 1, format: "csv", headerMode: "firstRow", dateConvention: "unresolved", numberConvention: "unresolved", schema: [{ name: "total", dataType: "Int64" }] } },
    ));
    expect(await screen.findByText(`Proyecto “${project.name}” guardado.`)).toBeInTheDocument();
    await waitFor(() => expect(listSpy.mock.calls.length).toBeGreaterThanOrEqual(2));

    const deleteButton = await screen.findByRole("button", { name: /^Eliminar(?! proyecto)/ });
    fireEvent.click(deleteButton);
    const dialog = screen.getByRole("alertdialog", { name: `Eliminar “${project.name}”` });
    expect(dialog).toHaveTextContent("El archivo que tengas abierto no se cierra.");
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(deleteSpy).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /^Eliminar(?! proyecto)/ }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar proyecto" }));
    await waitFor(() => expect(deleteSpy).toHaveBeenCalledWith(project.id));
    expect(await screen.findByText(`Proyecto “${project.name}” eliminado. El archivo abierto se conserva.`)).toBeInTheDocument();
    expect(screen.getByText("ventas.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(screen.getByText("Todavía no hay proyectos guardados.")).toBeInTheDocument();
  });

  it("abre desde el catálogo el proyecto recién guardado y restaura su workspace", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.49.0", platform: "windows" });

    const dataset: DatasetPreview = {
      fileName: "clientes.csv", fileSizeBytes: 96, rowCount: 75, columnCount: 1,
      columns: [{ name: "email", dataType: "String" }], rows: [["ana@example.com"]],
    };
    const project: ProjectSummary = {
      id: "project-reopen", name: "Clientes durable", datasetFileName: dataset.fileName,
      rowCount: dataset.rowCount, columnCount: dataset.columnCount,
      createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    let catalog: ProjectSummary[] = [];
    const listSpy = vi.spyOn(bridge, "listProjects").mockImplementation(async () => ({ projects: catalog, recoveryCandidate: null }));
    const saveSpy = vi.spyOn(bridge, "saveProject").mockImplementation(async () => {
      catalog = [project];
      return project;
    });
    const openSpy = vi.spyOn(bridge, "openProject").mockResolvedValue({
      project,
      dataset: { ...dataset, rowCount: 200_000 },
      workspace: { qualityRules: [{ column: "email", kind: "not_null", maxInvalid: 0 }], recipeDraft: null, reviewTab: "preview", previewOffset: 50, activePhase: "prepare", queryEngine: "duckdb", analysisSampleRows: 50_000, performanceProfile: "maximum", exportFormat: "bundle", privacyMode: "hash", comparisonKeyColumns: ["email", "missing", "email"], joinType: "full" },
      profile: { rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [], numericCorrelations: { columns: ["a", "b"], pairs: [], sampledRowCount: 0, truncated: false } },
    });
    const pageSpy = vi.spyOn(bridge, "getDatasetPage").mockResolvedValue({
      offset: 50,
      rows: [["lucia@example.com"]],
    });
    mockDatasetLoad(dataset);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByRole("heading", { name: "Limpia tus datos" });
    await switchPhase("Cargar");
    fireEvent.click(screen.getByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(screen.getByText("Guardar y administrar proyectos"));

    const projectName = await screen.findByRole("textbox", { name: "Nombre del proyecto" });
    fireEvent.change(projectName, { target: { value: project.name } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar proyecto nuevo" }));
    await waitFor(() => expect(saveSpy).toHaveBeenCalledWith(
      null,
      project.name,
      { qualityRules: [], recipeDraft: null, reviewTab: "diagnosis", previewOffset: 0, activePhase: "load", queryEngine: "polars", analysisSampleRows: 100_000, performanceProfile: "balanced", exportFormat: "csv_excel", privacyMode: "none", comparisonKeyColumns: [], joinType: "inner", importProfile: { version: 1, format: "csv", headerMode: "firstRow", dateConvention: "unresolved", numberConvention: "unresolved", schema: [{ name: "email", dataType: "String" }] } },
    ));
    await waitFor(() => expect(listSpy.mock.calls.length).toBeGreaterThanOrEqual(2));

    fireEvent.click(await screen.findByRole("button", { name: /^Abrir\b/ }));
    await waitFor(() => expect(openSpy).toHaveBeenCalledWith(project.id));
    expect(await screen.findByText("clientes.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-current", "step");
    fireEvent.click(screen.getByRole("button", { name: "Datos y análisis" }));
    const comparison = screen.getByRole("region", { name: "Elige la clave y el otro archivo" });
    expect(within(comparison).getByRole("checkbox", { name: /email/ })).toBeChecked();
    expect(screen.getByRole("tab", { name: "Vista previa" })).toHaveAttribute("aria-selected", "true");
    fireEvent.click(screen.getByRole("tab", { name: "Diagnóstico" }));
    // The SQL query lives in the top bar only; it keeps the project's engine.
    fireEvent.click(screen.getByRole("button", { name: "Consulta SQL" }));
    const queryDrawer = await screen.findByRole("dialog", { name: "Consulta SQL" });
    expect(await within(queryDrawer).findByRole("combobox", { name: "Motor de consulta" })).toHaveValue("duckdb");
    fireEvent.keyDown(queryDrawer, { key: "Escape" });
    expect(screen.getByRole("combobox", { name: "Filas de muestra para correlaciones" })).toHaveValue("50000");
    fireEvent.click(screen.getByText("Preferencias y recursos"));
    expect(screen.getByRole("combobox", { name: "Modo de rendimiento" })).toHaveValue("maximum");
    fireEvent.click(screen.getByRole("tab", { name: "Vista previa" }));
    expect(await screen.findByRole("cell", { name: "lucia@example.com" })).toBeInTheDocument();
    expect(screen.getByText(/Filas 51–51 de 200\D?000/)).toBeInTheDocument();
    expect(pageSpy).toHaveBeenCalledWith(50, 50);

    await switchPhase("Entregar");
    expect(screen.getByText("email: no admite valores nulos · no se permiten incumplimientos.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));
    expect(screen.getByRole("combobox", { name: "Columna regla 1" })).toHaveValue("email");
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("bundle");
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toHaveValue("hash");
  });

  it("analiza automáticamente un proyecto abierto que no incluya un perfil durable", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const project: ProjectSummary = {
      id: "project-without-profile", name: "Sin perfil", datasetFileName: "simple.csv",
      rowCount: 1, columnCount: 1, createdAt: "2026-08-20T00:00:00Z", updatedAt: "2026-08-21T00:00:00Z",
    };
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [project], recoveryCandidate: null });
    vi.spyOn(bridge, "openProject").mockResolvedValue({
      project,
      dataset: {
        fileName: "simple.csv", fileSizeBytes: 16, rowCount: 1, columnCount: 1,
        columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
      },
      workspace: { qualityRules: [], recipeDraft: null },
      profile: null,
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState());
    const profileSpy = vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 1,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [],
    });

    renderAppWithHeaderConfirmation();
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    fireEvent.click(await screen.findByRole("button", { name: /^Abrir\b/ }));

    expect(await findProposal()).toBeInTheDocument();
    await openQualityAndAnalyze();
    expect(screen.getByText(/de las celdas tienen dato/)).toBeInTheDocument();
    expect(profileSpy).toHaveBeenCalledOnce();
  });

  it("permite reintentar el diagnóstico automático tras un fallo sin duplicar controles", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.26.0", platform: "windows",
    });
    const dataset: DatasetPreview = {
      fileName: "reintento.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    };
    const profileSpy = vi.spyOn(bridge, "getDatasetProfile")
      .mockRejectedValueOnce(new Error("fallo temporal"))
      .mockResolvedValue({
        rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0,
        duplicatePercentage: 0, columns: [],
      });
    mockDatasetLoad(dataset);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");

    // In Limpiar the retry lives in the error notice; the footer does not repeat it.
    expect(await screen.findAllByRole("button", { name: "Reintentar análisis" })).toHaveLength(1);
    expect(screen.queryByRole("button", { name: "Analizar calidad" })).not.toBeInTheDocument();
    expect(profileSpy).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Limpiar" }));
    const retry = await screen.findByRole("button", { name: "Reintentar análisis" });
    expect(screen.queryByRole("button", { name: "Continuar a Entregar" })).not.toBeInTheDocument();
    fireEvent.click(retry);

    expect(await screen.findByRole("button", { name: "Continuar a Entregar" })).toBeEnabled();
    expect(profileSpy).toHaveBeenCalledTimes(2);
  });

  it("descarta perfiles que terminan después de una revisión más nueva", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const initial: DatasetPreview = {
      fileName: "revision.csv", fileSizeBytes: 64, rowCount: 4, columnCount: 1,
      columns: [{ name: "valor", dataType: "String" }], rows: [["1"], ["2"], ["3"], ["4"]],
    };
    const afterFirstChange = { ...initial, rowCount: 3, rows: [["1"], ["2"], ["3"]] };
    const afterSecondChange = { ...initial, rowCount: 2, rows: [["1"], ["2"]] };
    const initialProfile: DatasetProfile = {
      rowCount: 4, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [],
    };
    const staleProfile: DatasetProfile = {
      rowCount: 3, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [],
    };
    const latestProfile: DatasetProfile = {
      rowCount: 2, duplicateRowCount: 1, nearDuplicateRowCount: 0, duplicatePercentage: 50, columns: [],
    };
    let resolveStaleProfile!: (profile: DatasetProfile) => void;
    const staleProfilePromise = new Promise<DatasetProfile>((resolve) => { resolveStaleProfile = resolve; });
    const profileSpy = vi.spyOn(bridge, "getDatasetProfile")
      .mockResolvedValueOnce(initialProfile)
      .mockReturnValueOnce(staleProfilePromise)
      .mockResolvedValue(latestProfile);
    mockDatasetLoad(initial);
    const removeRowsSpy = vi.spyOn(bridge, "removeEmptyRows")
      .mockResolvedValueOnce({ dataset: afterFirstChange, affectedRowCount: 1 })
      .mockResolvedValueOnce({ dataset: afterSecondChange, affectedRowCount: 1 });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    await switchPhase("Limpiar");
    openTool("Limpiar texto y filas");
    fireEvent.click(screen.getByRole("button", { name: "Eliminar filas vacías" }));
    await waitFor(() => expect(profileSpy).toHaveBeenCalledTimes(2));
    await screen.findByRole("heading", { name: "Analizando calidad" });

    fireEvent.click(screen.getByRole("button", { name: "Eliminar filas vacías" }));
    await waitFor(() => expect(removeRowsSpy).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(profileSpy).toHaveBeenCalledTimes(3));
    const currentDuplicatePlan = await screen.findByRole("checkbox", { name: "Quitar 1 fila duplicada" });
    await waitFor(() => expect(currentDuplicatePlan).toBeChecked());

    await act(async () => {
      resolveStaleProfile(staleProfile);
      await staleProfilePromise;
    });
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Quitar 1 fila duplicada" })).toBeChecked();
    });
  });

  it("dice qué está cargando mientras llega el panel de proyectos", async () => {
    projectsPanelGate.suspend = true;
    try {
      renderAppWithHeaderConfirmation();
      fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
      const loading = await screen.findByText("Cargando proyectos guardados…");
      expect(loading).toHaveAttribute("role", "status");
      expect(loading).not.toHaveAttribute("aria-hidden");
    } finally {
      projectsPanelGate.suspend = false;
    }
  });

  it("explica cómo conectar el motor cuando se abre en navegador", async () => {
    renderAppWithHeaderConfirmation();

    expect(screen.getByRole("heading", { name: "Columnia" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Flujo de preparación de datos" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Cargar/ })).toHaveAttribute("aria-current", "step");
    expect(screen.queryByRole("button", { name: "Continuar a Limpiar" })).not.toBeInTheDocument();
    const lockedReview = screen.getByRole("button", { name: "Limpiar" });
    expect(lockedReview).toHaveAttribute("aria-disabled", "true");
    expect(lockedReview).toHaveAttribute("aria-describedby", "dataset-required-hint");
    fireEvent.click(lockedReview);
    expect(screen.getByRole("button", { name: /Cargar/ })).toHaveAttribute("aria-current", "step");
    expect(screen.getByRole("link", { name: "Saltar al contenido principal" })).toHaveAttribute(
      "href",
      "#main-content",
    );
    expect(screen.getByRole("main")).toHaveAttribute("id", "main-content");
    expect(
      await screen.findByText(/Desde el navegador no se pueden abrir archivos/),
    ).toBeInTheDocument();
  });

  it("expone landmarks y la descripción accesible del panel legal en la interfaz renderizada", async () => {
    renderAppWithHeaderConfirmation();

    expect(screen.getByRole("link", { name: "Saltar al contenido principal" })).toHaveAttribute(
      "href",
      "#main-content",
    );
    expect(screen.getByRole("complementary", { name: "Navegación principal" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Flujo de preparación de datos" })).toBeInTheDocument();
    expect(screen.getByRole("main")).toHaveAttribute("id", "main-content");
    expect(screen.getByRole("region", { name: "Etapa Cargar" })).toHaveAttribute("aria-busy", "false");

    fireEvent.click(screen.getByText("Licencia y privacidad"));
    const legalPanel = screen.getByRole("region", {
      name: "Licencia y privacidad de Columnia",
      description: /Columnia procesa los datos en este equipo/,
    });
    expect(legalPanel).toHaveAttribute("aria-labelledby", "legal-panel-title");
    expect(legalPanel).toHaveAttribute("aria-describedby", "legal-panel-summary");
  });

  it("carga y presenta el resumen de un CSV desde el runtime de escritorio", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    const loadSpy = mockDatasetLoad({
      fileName: "temperaturas.csv",
      fileSizeBytes: 2048,
      rowCount: 2,
      columnCount: 2,
      columns: [
        { name: "city", dataType: "String" },
        { name: "temperature", dataType: "Int64" },
      ],
      rows: [
        ["Santo Domingo", "30"],
        ["Santiago", null],
      ],
    });

    render(<App />);
    const button = await screen.findByRole("button", { name: "Elegir archivo" });
    fireEvent.click(button);
    const headerDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de temperaturas.csv" });
    expect(loadSpy).not.toHaveBeenCalled();
    fireEvent.click(within(headerDialog).getByRole("radio", { name: /Conservar la primera fila como datos/ }));
    fireEvent.click(within(headerDialog).getByText("Interpretación de fechas y números (opcional)"));
    fireEvent.change(within(headerDialog).getByRole("combobox", { name: "Fechas" }), { target: { value: "dmy" } });
    fireEvent.change(within(headerDialog).getByRole("combobox", { name: "Números" }), { target: { value: "commaDecimalDotGrouping" } });
    fireEvent.click(await within(headerDialog).findByRole("button", { name: "Cargar archivo" }));

    expect(await screen.findByText("temperaturas.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledWith(
      "selection-test", null, "generated", expect.any(Function), null, "dmy", "commaDecimalDotGrouping",
    );
    expect(within(screen.getByRole("navigation", { name: "Flujo de preparación de datos" })).getByRole("button", { name: /Limpiar/ })).toHaveAttribute("aria-current", "step");
    expect(await findProposal()).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Elegir archivo" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Exportar CSV para Excel" })).not.toBeInTheDocument();
    expect(screen.getByText(/ · 2[.,]0 KiB$/)).toBeInTheDocument();
    await openQualityAndAnalyze();
    const diagnosisTab = screen.getByRole("tab", { name: "Diagnóstico" });
    const previewTab = screen.getByRole("tab", { name: "Vista previa" });
    expect(diagnosisTab).toHaveAttribute("aria-controls", "review-diagnosis-panel");
    expect(diagnosisTab).toHaveAttribute("tabindex", "0");
    diagnosisTab.focus();
    fireEvent.keyDown(diagnosisTab, { key: "ArrowRight" });
    expect(previewTab).toHaveFocus();
    expect(previewTab).toHaveAttribute("aria-selected", "true");
    expect(previewTab).toHaveAttribute("tabindex", "0");
    expect(screen.getByRole("tabpanel", { name: "Vista previa" })).toHaveAttribute(
      "id",
      "review-preview-panel",
    );
    expect(screen.getByRole("cell", { name: "Santo Domingo" })).toBeInTheDocument();
    expect(screen.getByText("nulo")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    expect(screen.getByRole("button", { name: "Elegir otro archivo" })).toBeInTheDocument();
    expect(screen.getByText("temperaturas.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
  });

  it("requiere confirmar la estimación antes de materializar una fuente grande", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.26.0",
      platform: "windows",
    });
    const fileSizeBytes = 512 * 1024 * 1024;
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
      selectionId: "large-source-selection",
      fileName: "clientes-grande.csv",
      fileSizeBytes,
      format: "csv",
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: resourceEstimate(fileSizeBytes, "sourceBacked"),
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState({
      canUndo: false,
      entryCount: 1,
      currentIndex: 0,
      entries: [{ id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: true }],
    }));
    const loadSpy = vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue({
      fileName: "clientes-grande.csv",
      fileSizeBytes,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "cliente_id", dataType: "String" }],
      rows: [["00123"]],
    });

    render(<App />);
    await chooseFile("Elegir archivo");
    const dialog = await screen.findByRole("dialog", { name: "Revisar encabezados de clientes-grande.csv" });
    expect(within(dialog).getByText(/Por bloques, desde el disco/)).toBeInTheDocument();
    expect(loadSpy).not.toHaveBeenCalled();

    fireEvent.click(await within(dialog).findByRole("button", { name: "Cargar archivo" }));
    expect(await screen.findByText("clientes-grande.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledWith("large-source-selection", null, "firstRow", expect.any(Function), null, null, null);
  });

  it("deja revisar valores con ceros iniciales y columnas ambiguas en la vista previa", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.26.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "identificadores.csv",
      fileSizeBytes: 80,
      rowCount: 1,
      columnCount: 3,
      columns: [
        { name: "identificador", dataType: "String" },
        { name: "total", dataType: "String" },
        { name: "total_duplicated_0", dataType: "String" },
      ],
      rows: [["00123", "1.00", "2.50"]],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Datos y análisis");

    expect(screen.getByRole("columnheader", { name: /identificador/ })).toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: /^total / })).toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: /total_duplicated_0/ })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "00123" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "1.00" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "2.50" })).toBeInTheDocument();
  });

  it("navega por páginas usando el dataset activo en Rust", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "ciudades.csv",
      fileSizeBytes: 4096,
      rowCount: 75,
      columnCount: 1,
      columns: [{ name: "city", dataType: "String" }],
      rows: [["Santo Domingo"]],
    });
    const pageSpy = vi.spyOn(bridge, "getDatasetPage").mockResolvedValue({
      offset: 50,
      rows: [["Puerto Plata"]],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Datos y análisis");
    fireEvent.click(await screen.findByRole("button", { name: "Siguiente" }));

    expect(await screen.findByRole("cell", { name: "Puerto Plata" })).toBeInTheDocument();
    expect(screen.getByText(/Filas 51–51 de 75/)).toBeInTheDocument();
    expect(pageSpy).toHaveBeenCalledWith(50, 50);
    expect(screen.getByRole("button", { name: "Anterior" })).toBeEnabled();
  });

  it("muestra el progreso recibido durante la carga y el análisis", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.2.0",
      platform: "windows",
    });

    let resolveLoad!: (dataset: DatasetPreview) => void;
    const loadPromise = new Promise<DatasetPreview>((resolve) => {
      resolveLoad = resolve;
    });
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
      selectionId: "selection-progress", fileName: "progreso.csv", fileSizeBytes: 128,
      format: "csv", sheets: [], defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: resourceEstimate(128),
    });
    vi.spyOn(bridge, "loadDatasetSelection").mockImplementation((_selectionId, _sheetId, _headerMode, onProgress) => {
      onProgress?.({ operation: "load", stage: "Leyendo y detectando columnas", percent: 25 });
      return loadPromise;
    });

    let resolveProfile!: (profile: DatasetProfile) => void;
    const profilePromise = new Promise<DatasetProfile>((resolve) => {
      resolveProfile = resolve;
    });
    vi.spyOn(bridge, "getDatasetProfile").mockImplementation((onProgress) => {
      onProgress?.({ operation: "profile", stage: "Analizando columnas", percent: 60 });
      return profilePromise;
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");

    expect(
      await screen.findByRole("progressbar", { name: "Progreso: Leyendo y detectando columnas" }),
    ).toHaveAttribute("value", "25");

    resolveLoad({
      fileName: "progreso.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "value", dataType: "Int64" }],
      rows: [["1"]],
    });
    await screen.findByText("progreso.csv", { selector: ".dataset-bar__name" });
    expect(
      await screen.findByRole("progressbar", { name: "Progreso: Analizando columnas" }),
    ).toHaveAttribute("value", "60");

    resolveProfile({
      rowCount: 1,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [],
    });
    expect(await findProposal()).toBeInTheDocument();
  });

  it("solo compara el esquema con el perfil anterior al recargar el mismo archivo (UX-01)", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.26.0", platform: "windows" });
    const source = (selectionId: string, fileName: string) => ({
      selectionId, fileName, fileSizeBytes: 128, format: "csv" as const, sheets: [], defaultSheetId: null,
      isCompressedContainer: false, resourceEstimate: resourceEstimate(128),
    });
    const dataset = (fileName: string): DatasetPreview => ({
      fileName, fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["1"]],
    });
    mockDatasetLoad(dataset("activo.csv"));
    vi.spyOn(bridge, "pickDatasetSource")
      .mockResolvedValueOnce(source("selection-active", "activo.csv"))
      .mockResolvedValueOnce(source("selection-other", "clientes.csv"))
      .mockResolvedValueOnce(source("selection-again", "activo.csv"));
    vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue(dataset("activo.csv"));
    vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    vi.spyOn(bridge, "discardDatasetSelection").mockResolvedValue(undefined);
    const preview = vi.mocked(bridge.previewDatasetSelection);
    const expectedProfileFor = (selectionId: string) =>
      preview.mock.calls.filter((call) => call[0] === selectionId).at(-1)?.[3];

    render(<App />);
    await chooseFile("Elegir archivo");
    const first = await screen.findByRole("dialog", { name: "Revisar encabezados de activo.csv" });
    fireEvent.click(await within(first).findByRole("button", { name: "Cargar archivo" }));
    await screen.findByText("activo.csv", { selector: ".dataset-bar__name" });

    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    // The button stays disabled while the loaded dataset is still being analysed.
    const selectOther = await screen.findByRole("button", { name: "Elegir otro archivo" });
    await waitFor(() => expect(selectOther).toBeEnabled());
    fireEvent.click(selectOther);
    const other = await screen.findByRole("dialog", { name: "Revisar encabezados de clientes.csv" });
    await within(other).findByRole("button", { name: "Cargar archivo" });
    expect(expectedProfileFor("selection-other")).toBeNull();
    fireEvent.click(within(other).getByRole("button", { name: "Cancelar" }));

    const selectAgain = await screen.findByRole("button", { name: "Elegir otro archivo" });
    await waitFor(() => expect(selectAgain).toBeEnabled());
    fireEvent.click(selectAgain);
    const again = await screen.findByRole("dialog", { name: "Revisar encabezados de activo.csv" });
    await within(again).findByRole("button", { name: "Cargar archivo" });
    expect(expectedProfileFor("selection-again")).toMatchObject({ version: 1, format: "csv" });
  });

  it("conserva el dataset activo y permite reintentar si falla la cancelación de una sustitución", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.4.0",
      platform: "windows",
    });
    const activeDataset: DatasetPreview = {
      fileName: "activo.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "value", dataType: "Int64" }],
      rows: [["1"]],
    };
    let rejectReplacement!: (reason: unknown) => void;
    const replacementPromise = new Promise<DatasetPreview>((_resolve, reject) => {
      rejectReplacement = reject;
    });
    vi.spyOn(bridge, "pickDatasetSource")
      .mockResolvedValueOnce({ selectionId: "selection-active", fileName: "activo.csv", fileSizeBytes: 128, format: "csv", sheets: [], defaultSheetId: null, isCompressedContainer: false, resourceEstimate: resourceEstimate(128) })
      .mockResolvedValueOnce({ selectionId: "selection-replacement", fileName: "nuevo.csv", fileSizeBytes: 128, format: "csv", sheets: [], defaultSheetId: null, isCompressedContainer: false, resourceEstimate: resourceEstimate(128) });
    vi.spyOn(bridge, "loadDatasetSelection")
      .mockResolvedValueOnce(activeDataset)
      .mockImplementationOnce((_selectionId, _sheetId, _headerMode, onProgress) => {
        onProgress?.({ operation: "load", stage: "Leyendo y detectando columnas", percent: 25 });
        return replacementPromise;
      });
    const cancelSpy = vi.spyOn(bridge, "cancelOperation")
      .mockRejectedValueOnce(new Error("bridge unavailable"))
      .mockResolvedValue(undefined);

    render(<App />);
    await chooseFile("Elegir archivo");
    const activeHeaderDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de activo.csv" });
    fireEvent.click(await within(activeHeaderDialog).findByRole("button", { name: "Cargar archivo" }));
    await screen.findByText("activo.csv", { selector: ".dataset-bar__name" });
    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    await chooseFile("Elegir otro archivo");
    const replacementHeaderDialog = await screen.findByRole("dialog", { name: "Revisar encabezados de nuevo.csv" });
    fireEvent.click(await within(replacementHeaderDialog).findByRole("button", { name: "Cargar archivo" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cancelar" }));

    expect(cancelSpy).toHaveBeenNthCalledWith(1, "load");
    expect(await screen.findByText("No se pudo solicitar la cancelación: bridge unavailable")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Cargando archivo" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(await screen.findByRole("button", { name: "Cancelando…" })).toBeDisabled();
    expect(cancelSpy).toHaveBeenNthCalledWith(2, "load");
    rejectReplacement("Operación cancelada por el usuario.");
    expect(await screen.findByText("activo.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
  });

  it("exporta el dataset activo sin solicitar una ruta en la interfaz", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.5.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "ventas.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }],
      rows: [["100"]],
    });
    const exportSpy = vi.spyOn(bridge, "exportDataset").mockImplementation(
      async (format, qualityRules, allowUnvalidated, onProgress) => {
        onProgress?.({ operation: "export", stage: "Escribiendo dataset", percent: 25 });
        expect(format).toBe("parquet");
        expect(qualityRules).toEqual([]);
        expect(allowUnvalidated).toBe(true);
        return {
          fileName: "ventas-columnia.parquet",
          fileSizeBytes: 2048,
          format: "Parquet",
          protectedColumnCount: 0,
          protectedColumns: [],
          replacedControlCellCount: 0,
        };
      },
    );

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByText("ventas.csv", { selector: ".dataset-bar__name" });
    expect(screen.queryByRole("button", { name: "Exportar Parquet" })).not.toBeInTheDocument();
    await switchPhase("Entregar");
    fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), {
      target: { value: "parquet" },
    });
    expect(screen.getByRole("button", { name: "Exportar Parquet" })).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("checkbox", { name: /Confirmo que quiero exportar sin validar/ }));
    fireEvent.click(screen.getByRole("button", { name: "Exportar Parquet" }));

    expect(await screen.findByRole("heading", { name: "Copia lista" })).toBeInTheDocument();
    expect(screen.getByText(/^ventas-columnia\.parquet · Parquet · /)).toHaveTextContent(/2[.,]0 KiB/);
    expect(exportSpy).toHaveBeenCalledOnce();
    expect(screen.queryByLabelText("Ruta de exportación")).not.toBeInTheDocument();
  });

  it("ignora un segundo clic de exportación mientras la primera entrega sigue pendiente", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.5.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "ventas.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }],
      rows: [["100"]],
    });
    let resolveExport!: (value: null) => void;
    const exportPromise = new Promise<null>((resolve) => { resolveExport = resolve; });
    const exportSpy = vi.spyOn(bridge, "exportDataset").mockReturnValue(exportPromise);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByText("ventas.csv", { selector: ".dataset-bar__name" });
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    const exportButton = screen.getByRole("button", { name: "Exportar CSV para Excel" });
    act(() => {
      fireEvent.click(exportButton);
      fireEvent.click(exportButton);
    });

    expect(exportSpy).toHaveBeenCalledOnce();
    resolveExport(null);
    await waitFor(() => expect(exportButton).not.toHaveAttribute("aria-disabled", "true"));
  });

  it("valida un contrato aprobado y envía sus reglas al exportar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.24.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 10, columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }], rows: [["100"]],
    });
    const validationSpy = vi.spyOn(bridge, "validateQualityRules").mockResolvedValue({
      passed: true, rowCount: 10, totalRules: 1, failedRules: 0,
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0, checkedCount: 10, invalidCount: 0, invalidPct: 0, passed: true }],
    });
    const exportSpy = vi.spyOn(bridge, "exportDataset").mockResolvedValue(null);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByRole("heading", { name: "Limpia tus datos" });
    await openQualityAndAnalyze();
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV para Excel" }));

    expect(await screen.findByText("Contrato aprobado")).toBeInTheDocument();
    expect(validationSpy).toHaveBeenCalledWith([{ column: "total", kind: "not_null", maxInvalid: 0 }]);
    await waitFor(() => expect(exportSpy).toHaveBeenCalledWith(
      "csv_excel", [{ column: "total", kind: "not_null", maxInvalid: 0 }], false, expect.any(Function), "none",
    ));
    // FUN-10: paging the preview in Revisar keeps the approved contract.
    vi.spyOn(bridge, "getDatasetPage").mockResolvedValue({ offset: 50, rows: [["200"]] });
    await switchPhase("Datos y análisis");
    fireEvent.click(await screen.findByRole("tab", { name: "Vista previa" }));
    fireEvent.click(await screen.findByRole("button", { name: "Siguiente" }));
    expect(await screen.findByRole("cell", { name: "200" })).toBeInTheDocument();
    await switchPhase("Entregar");
    expect(screen.getByText("Contrato aprobado")).toBeInTheDocument();
  });

  it("bloquea la exportación cuando el contrato falla o cambia después de validarse", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.24.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "clientes.csv", fileSizeBytes: 128, rowCount: 4, columnCount: 1,
      columns: [{ name: "correo", dataType: "String" }], rows: [[null]],
    });
    vi.spyOn(bridge, "validateQualityRules")
      .mockResolvedValueOnce({
        passed: false, rowCount: 4, totalRules: 1, failedRules: 1,
        rules: [{ column: "correo", kind: "not_null", maxInvalid: 0, checkedCount: 4, invalidCount: 1, invalidPct: 25, passed: false }],
      })
      .mockResolvedValueOnce({
        passed: true, rowCount: 4, totalRules: 1, failedRules: 0,
        rules: [{ column: "correo", kind: "not_null", maxInvalid: 0, checkedCount: 4, invalidCount: 0, invalidPct: 0, passed: true }],
      });
    const exportSpy = vi.spyOn(bridge, "exportDataset").mockResolvedValue(null);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await openQualityAndAnalyze();
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV para Excel" }));
    expect(await screen.findByText("Contrato fallido")).toBeInTheDocument();
    expect(exportSpy).not.toHaveBeenCalled();

    // Tras un contrato fallido el botón no repite la misma validación: cambiar
    // la tolerancia deja la regla desactualizada y lo desbloquea.
    fireEvent.change(screen.getByRole("spinbutton", { name: "Incumplimientos máximos regla 1" }), { target: { value: "1" } });
    expect(screen.getByText("Resultado desactualizado")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Validar y exportar CSV para Excel" })).not.toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV para Excel" }));
    expect(await screen.findByText("Contrato aprobado")).toBeInTheDocument();
    await waitFor(() => expect(exportSpy).toHaveBeenCalledTimes(1));
  });

  it("normaliza los nombres de columnas desde Preparar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.7.0",
      platform: "windows",
    });
    const original: DatasetPreview = {
      fileName: "ventas.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "Año Venta", dataType: "Int64" }],
      rows: [["2026"]],
    };
    mockDatasetLoad(original);
    const normalizeSpy = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: {
        ...original,
        columns: [{ name: "ano_venta", dataType: "Int64" }],
      },
      changedCellCount: 0,
      affectedRowCount: 0,
      removedRowCount: 0,
      renamedColumnCount: 1,
      renames: [{ from: "Año Venta", to: "ano_venta" }],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    applyProposalWithColumnNames();

    expect(await screen.findByText("Propuesta aplicada: 1 columna renombrada.")).toBeInTheDocument();
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Limpiar" })).toHaveAttribute("aria-description", "Completada");
    expect(normalizeSpy).toHaveBeenCalledWith(expect.objectContaining({ trimText: false, normalizeSentinels: false, normalizeColumnNames: true, removeDuplicates: false }), expect.any(Function));

    await switchPhase("Datos y análisis");
    fireEvent.click(screen.getByRole("tab", { name: "Vista previa" }));
    expect(screen.getByRole("columnheader", { name: /ano_venta/ })).toBeInTheDocument();
  });

  it("recorta espacios y normaliza columnas de texto seleccionadas", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.8.0",
      platform: "windows",
    });
    const original: DatasetPreview = {
      fileName: "clientes.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 2,
      columns: [
        { name: "city", dataType: "String" },
        { name: "code", dataType: "String" },
      ],
      rows: [[" Bogotá ", "A1"]],
    };
    mockDatasetLoad(original);
    const trimSpy = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: { ...original, rows: [["Bogotá", "A1"]] },
      affectedRowCount: 1,
      changedCellCount: 1,
      removedRowCount: 0,
      renamedColumnCount: 0,
      renames: [],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });
    const normalizeSpy = vi.spyOn(bridge, "normalizeTextValues").mockResolvedValue({
      dataset: { ...original, rows: [["bogota", "A1"]] },
      affectedRowCount: 1,
      changedCellCount: 1,
      changedColumns: [{ name: "city", changedCellCount: 1 }],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ }));

    expect(await screen.findByText("Propuesta aplicada: 1 celda actualizada.")).toBeInTheDocument();
    expect(trimSpy).toHaveBeenCalledWith(expect.objectContaining({ trimText: true, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false }), expect.any(Function));

    openTool("Limpiar texto y filas");
    fireEvent.click(screen.getByRole("checkbox", { name: "city" }));
    fireEvent.click(screen.getByRole("button", { name: "Normalizar 1 columna" }));

    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText("Se normalizó texto en 1 celda en 1 fila.")).toBeInTheDocument();
    expect(normalizeSpy).toHaveBeenCalledWith(["city"], true);
  });

  it("aplica las correcciones recomendadas como una sola revisión", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.9.0",
      platform: "windows",
    });
    const original: DatasetPreview = {
      fileName: "lote.csv",
      fileSizeBytes: 128,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "Ciudad Nombre", dataType: "String" }],
      rows: [[" Santo Domingo "]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: {
        ...original,
        columns: [{ name: "ciudad_nombre", dataType: "String" }],
        rows: [["Santo Domingo"]],
      },
      changedCellCount: 1,
      affectedRowCount: 1,
      removedRowCount: 0,
      renamedColumnCount: 1,
      renames: [{ from: "Ciudad Nombre", to: "ciudad_nombre" }],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    applyProposalWithColumnNames();

    expect(
      await screen.findByText(/Propuesta aplicada: 1 celda actualizada y 1 columna renombrada/),
    ).toBeInTheDocument();
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Rehacer" })).toHaveAttribute("aria-disabled", "true");
    expect(applySpy).toHaveBeenCalledWith(expect.objectContaining({ trimText: true, normalizeSentinels: false, normalizeColumnNames: true, removeDuplicates: false }), expect.any(Function));
  });

  it("calcula y presenta el perfil de calidad del dataset", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "calidad.csv",
      fileSizeBytes: 1024,
      rowCount: 3,
      columnCount: 1,
      columns: [{ name: "temperature", dataType: "Int64" }],
      rows: [["30"], [null], ["28"]],
    });
    const profileSpy = vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 3,
      duplicateRowCount: 1,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 33.333,
      columns: [
        {
          name: "temperature",
          dataType: "Int64",
          nullCount: 1,
          completenessPercentage: 66.666,
          uniqueCount: 2,
          minimum: "28",
          maximum: "30",
          mean: 29,
          emptyCount: null,
          minimumLength: null,
          maximumLength: null,
          averageLength: null,
          suggestedType: null,
          typeMatchPercentage: null,
          invalidTypeCount: null,
          sentinelCount: null,
          encodingIssueCount: null,
          privacySignal: null,
          standardDeviation: 1.414,
          firstQuartile: 28.5,
          median: 29,
          thirdQuartile: 29.5,
          outlierCount: 0,
          histogram: null,
          dateOrder: null,
          dateHasTime: null,
          untrimmedCount: null,
        },
      ],
    });
    const safeCorrectionSpy = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset: {
        fileName: "calidad.csv",
        fileSizeBytes: 1024,
        rowCount: 2,
        columnCount: 1,
        columns: [{ name: "temperature", dataType: "Int64" }],
        rows: [["30"], ["28"]],
      },
      changedCellCount: 0,
      affectedRowCount: 0,
      removedRowCount: 1,
      renamedColumnCount: 0,
      renames: [],
      typedColumnCount: 0,
      datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0,
      imputedCellCount: 0,
    });
    const undoSpy = vi.spyOn(bridge, "undoLastChange").mockResolvedValue({
      dataset: {
        fileName: "calidad.csv",
        fileSizeBytes: 1024,
        rowCount: 3,
        columnCount: 1,
        columns: [{ name: "temperature", dataType: "Int64" }],
        rows: [["30"], [null], ["28"]],
      },
      history: historyState({ canUndo: false, canRedo: true, currentIndex: 0 }),
      message: "Se deshizo el último cambio.",
    });
    const redoSpy = vi.spyOn(bridge, "redoLastChange").mockResolvedValue({
      dataset: {
        fileName: "calidad.csv",
        fileSizeBytes: 1024,
        rowCount: 2,
        columnCount: 1,
        columns: [{ name: "temperature", dataType: "Int64" }],
        rows: [["30"], ["28"]],
      },
      history: historyState({ canUndo: true, canRedo: false, currentIndex: 1 }),
      message: "Se rehízo el último cambio.",
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await openQualityAndAnalyze();

    const generalProfile = await screen.findByRole("region", {
      name: "Perfil de calidad por columna",
    });
    expect(within(generalProfile).getByRole("rowheader", { name: /temperature/ })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: localeText("66.7%", { exact: true }) })).toBeInTheDocument();
    expect(profileSpy).toHaveBeenCalledOnce();

    await switchPhase("Limpiar");
    expect(screen.getByRole("checkbox", { name: "Quitar 1 fila duplicada" })).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: /^Aplicar \d+ cambios?$/ }));
    expect(await screen.findByText(/^Propuesta aplicada:/)).toBeInTheDocument();
    expect(safeCorrectionSpy).toHaveBeenCalledWith(expect.objectContaining({
      trimText: false, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: true,
    }), expect.any(Function));
    await waitFor(() => expect(profileSpy).toHaveBeenCalledTimes(2));

    const result = await screen.findByRole("region", { name: "Listo: cambios aplicados" });
    fireEvent.click(within(result).getByRole("button", { name: "Deshacer estos cambios" }));
    await waitFor(() => expect(profileSpy).toHaveBeenCalledTimes(3));
    expect(undoSpy).toHaveBeenCalledOnce();

    fireEvent.click(await screen.findByRole("button", { name: "Rehacer el cambio deshecho" }));
    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText("Se rehízo el último cambio.")).toBeInTheDocument();
    await waitFor(() => expect(profileSpy).toHaveBeenCalledTimes(4));
    expect(redoSpy).toHaveBeenCalledOnce();
  });

  it("presenta las métricas específicas de columnas de texto", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "texto.csv",
      fileSizeBytes: 128,
      rowCount: 2,
      columnCount: 1,
      columns: [{ name: "city", dataType: "String" }],
      rows: [["Santo Domingo"], ["  "]],
    });
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 2,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [
        {
          name: "city",
          dataType: "String",
          nullCount: 0,
          completenessPercentage: 100,
          uniqueCount: 2,
          minimum: null,
          maximum: null,
          mean: null,
          emptyCount: 1,
          minimumLength: 2,
          maximumLength: 13,
          averageLength: 7.5,
          suggestedType: null,
          typeMatchPercentage: null,
          invalidTypeCount: null,
          sentinelCount: null,
          encodingIssueCount: null,
          privacySignal: null,
          standardDeviation: null,
          firstQuartile: null,
          median: null,
          thirdQuartile: null,
          outlierCount: null,
          histogram: null,
          dateOrder: null,
          dateHasTime: null,
          untrimmedCount: null,
        },
      ],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await openQualityAndAnalyze();

    expect(await screen.findByRole("region", { name: "Perfil de columnas de texto" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: localeText("7.5", { exact: true }) })).toBeInTheDocument();
  });

  it("muestra una sugerencia conservadora de tipo para texto", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "fechas.csv",
      fileSizeBytes: 256,
      rowCount: 10,
      columnCount: 1,
      columns: [{ name: "date_added", dataType: "String" }],
      rows: [["September 9, 2019"]],
    });
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 10,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [
        {
          name: "date_added",
          dataType: "String",
          nullCount: 0,
          completenessPercentage: 100,
          uniqueCount: 10,
          minimum: null,
          maximum: null,
          mean: null,
          emptyCount: 0,
          minimumLength: 7,
          maximumLength: 18,
          averageLength: 16,
          suggestedType: "date",
          typeMatchPercentage: 90,
          invalidTypeCount: 1,
          sentinelCount: null,
          encodingIssueCount: null,
          privacySignal: null,
          standardDeviation: null,
          firstQuartile: null,
          median: null,
          thirdQuartile: null,
          outlierCount: null,
          histogram: null,
          dateOrder: null,
          dateHasTime: null,
          untrimmedCount: null,
        },
      ],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await openQualityAndAnalyze();

    expect(await screen.findByRole("cell", { name: "Fecha" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: localeText("90.0%", { exact: true }) })).toBeInTheDocument();
  });

  it("presenta cuartiles y outliers en una tabla numérica separada", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: {},
    });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia",
      version: "0.1.0",
      platform: "windows",
    });
    mockDatasetLoad({
      fileName: "numeros.csv",
      fileSizeBytes: 128,
      rowCount: 5,
      columnCount: 1,
      columns: [{ name: "value", dataType: "Int64" }],
      rows: [["10"], ["11"], ["12"], ["13"], ["100"]],
    });
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 5,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [
        {
          name: "value",
          dataType: "Int64",
          nullCount: 0,
          completenessPercentage: 100,
          uniqueCount: 5,
          minimum: "10",
          maximum: "100",
          mean: 29.2,
          emptyCount: null,
          minimumLength: null,
          maximumLength: null,
          averageLength: null,
          suggestedType: null,
          typeMatchPercentage: null,
          invalidTypeCount: null,
          sentinelCount: null,
          encodingIssueCount: null,
          privacySignal: null,
          standardDeviation: 39.592,
          firstQuartile: 11,
          median: 12,
          thirdQuartile: 13,
          outlierCount: 1,
          histogram: null,
          dateOrder: null,
          dateHasTime: null,
          untrimmedCount: null,
        },
      ],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await openQualityAndAnalyze();

    expect(await screen.findByRole("region", { name: "Perfil de columnas numéricas" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: localeText("39.592", { exact: true }) })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "1" })).toBeInTheDocument();
  });

  it("permite elegir una hoja de Excel sin exponer la ruta al frontend", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.11.0", platform: "windows",
    });
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
      selectionId: "opaque-workbook-1",
      fileName: "ventas.xlsx",
      fileSizeBytes: 4096,
      format: "excel",
      sheets: [{ id: "0", name: "Resumen", hidden: false, mergedCellCount: 0 }, { id: "1", name: "Ventas 2026", hidden: false, mergedCellCount: 0 }],
      defaultSheetId: "0",
      isCompressedContainer: true,
      resourceEstimate: resourceEstimate(4096),
    });
    vi.spyOn(bridge, "inspectWorkbookSheets").mockResolvedValue([
      { id: "0", name: "Resumen", hidden: false, mergedCellCount: 0 },
      { id: "1", name: "Ventas 2026", hidden: false, mergedCellCount: 0 },
    ]);
    const loadSpy = vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue({
      fileName: "ventas.xlsx",
      fileSizeBytes: 4096,
      rowCount: 1,
      columnCount: 1,
      columns: [{ name: "total", dataType: "Float64" }],
      rows: [["125.5"]],
    });

    render(<App />);
    const selectDataset = await screen.findByRole("button", { name: "Elegir archivo" });
    selectDataset.focus();
    fireEvent.click(selectDataset);
    const dialog = await screen.findByRole("dialog", { name: /Elegir hoja de ventas.xlsx/ });
    expect(within(dialog).getByRole("option", { name: "Ventas 2026" })).toBeInTheDocument();
    expect(within(dialog).getByText(/ocupar bastante más memoria/)).toHaveAttribute("role", "note");
    const sheetSelect = within(dialog).getByLabelText("Hoja");
    const reviewSchema = within(dialog).getByRole("button", { name: "Revisar esquema" });
    expect(sheetSelect).toHaveFocus();
    reviewSchema.focus();
    fireEvent.keyDown(reviewSchema, { key: "Tab" });
    expect(sheetSelect).toHaveFocus();
    fireEvent.keyDown(sheetSelect, { key: "Tab", shiftKey: true });
    expect(reviewSchema).toHaveFocus();
    expect(loadSpy).not.toHaveBeenCalled();
    fireEvent.change(sheetSelect, { target: { value: "1" } });
    fireEvent.click(within(dialog).getByRole("radio", { name: /Generar encabezados/ }));
    fireEvent.click(reviewSchema);
    fireEvent.click(await within(dialog).findByRole("button", { name: "Cargar hoja" }));

    expect(await screen.findByText("ventas.xlsx", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(loadSpy).toHaveBeenCalledWith("opaque-workbook-1", "1", "generated", expect.any(Function), null, null, null);
    expect(JSON.stringify(loadSpy.mock.calls)).not.toContain("C:\\\\");
  });

  it("construye y aplica una receta estructural mediante una sola operación atómica", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({
      name: "Columnia", version: "0.15.0", platform: "windows",
    });
    const original: DatasetPreview = {
      fileName: "ventas.csv",
      fileSizeBytes: 256,
      rowCount: 1,
      columnCount: 2,
      columns: [
        { name: "Total venta", dataType: "String" },
        { name: "fecha", dataType: "String" },
      ],
      rows: [["10.50", "31-12-2026"]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: {
        ...original,
        columns: [
          { name: "total", dataType: "Float64" },
          { name: "fecha", dataType: "Date" },
        ],
      },
      changed: true,
      renamedColumnCount: 1,
      convertedColumnCount: 1,
      parsedDateColumnCount: 1,
      removedRowCount: 0,
      calculatedColumnCount: 0,
      replacedCellCount: 0,
      droppedColumnCount: 0,
      splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0,
      groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");

    expect(screen.queryByRole("tab", { name: "Transformaciones" })).not.toBeInTheDocument();
    openTool("Transformar columnas");

    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), {
      target: { value: "Total venta" },
    });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), {
      target: { value: "total" },
    });
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), {
      target: { value: "Total venta" },
    });
    fireEvent.change(screen.getByLabelText("Tipo destino 1"), {
      target: { value: "decimal" },
    });
    fireEvent.change(screen.getByLabelText("Columna de fecha 1"), {
      target: { value: "fecha" },
    });
    fireEvent.change(screen.getByLabelText("Formato de fecha 1"), {
      target: { value: "dmy" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirmar y aplicar" }));

    expect(applySpy).toHaveBeenCalledOnce();
    expect(applySpy).toHaveBeenCalledWith({
      renames: [{ from: "Total venta", to: "total" }],
      casts: [{ column: "Total venta", target: "decimal" }],
      dateParses: [{ column: "fecha", format: "dmy", target: "date" }],
      filters: [],
      calculatedColumn: null,
      findReplace: null,
      keepColumns: null,
      splitColumn: null,
      mergeColumns: null,
      outlierTreatments: [],
      groupSummary: null,
      contactNormalizations: [], textExtractions: [],
    }, null);
    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText("Receta aplicada: 1 renombre, 1 conversión y 1 fecha interpretada.")).toBeInTheDocument();
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toBeEnabled();
  });

  it("guarda el borrador de receta por el bridge sin entregar rutas", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.23.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 256, rowCount: 1, columnCount: 2,
      columns: [{ name: "total", dataType: "Float64" }, { name: "estado", dataType: "String" }],
      rows: [["10", "pendiente"]],
    };
    mockDatasetLoad(original);
    const saveSpy = vi.spyOn(bridge, "saveTransformRecipe").mockResolvedValue({
      version: 2, name: "Limpieza ventas", savedAt: "2026-08-14T12:00:00Z", sourceSchema: original.columns,
      recipe: { renames: [{ from: "estado", to: "situacion" }], casts: [], dateParses: [], filters: [], calculatedColumn: null, findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null, outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [] },
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    expect(screen.getByRole("button", { name: "Guardar receta" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByRole("button", { name: "Guardar receta" })).toHaveAccessibleDescription("Para guardar la receta, añade al menos una operación.");
    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "estado" } });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "situacion" } });
    fireEvent.change(screen.getByLabelText("Nombre de la receta"), { target: { value: "Limpieza ventas" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar receta" }));

    expect(await screen.findByText(/Receta guardada: Limpieza ventas/)).toBeInTheDocument();
    expect(saveSpy).toHaveBeenCalledWith(expect.objectContaining({ renames: [{ from: "estado", to: "situacion" }] }), "Limpieza ventas", [{ name: "estado", dataType: "String" }], null);
    expect(JSON.stringify(saveSpy.mock.calls)).not.toMatch(/path|\\\\/i);
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "estado_final" } });
    expect(screen.queryByText(/Receta guardada: Limpieza ventas/)).not.toBeInTheDocument();
  });

  it("carga una receta completa como borrador editable, confirma reemplazos y nunca la aplica", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.23.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 256, rowCount: 4, columnCount: 4,
      columns: [
        { name: "total", dataType: "Float64" }, { name: "estado", dataType: "String" },
        { name: "correo", dataType: "String" }, { name: "fecha", dataType: "String" },
      ], rows: [["10", "P-norte", "A@B.COM", "2026-08-14"]],
    };
    mockDatasetLoad(original);
    const fullRecipe: bridge.TransformRecipe = {
      renames: [{ from: "estado", to: "situacion" }], casts: [{ column: "total", target: "decimal" }],
      dateParses: [{ column: "fecha", format: "ymd", target: "date" }], filters: [{ column: "total", operator: "gte", value: "10" }],
      calculatedColumn: { name: "doble", source: "total", operation: "multiply", operand: { kind: "literal", value: "2" } },
      findReplace: { scope: "column", column: "estado", find: "P", replace: "Pendiente", regex: false }, keepColumns: ["total", "estado", "correo", "fecha"],
      splitColumn: { source: "estado", delimiter: "-", names: ["estado_base", "zona"], dropSource: false },
      mergeColumns: { sources: ["estado", "correo"], name: "contacto", separator: " ", dropSources: false },
      outlierTreatments: [{ column: "total", action: "cap" }], groupSummary: null,
      contactNormalizations: [{ column: "correo", kind: "email" }],
      textExtractions: [{ source: "estado", kind: "first_token", name: "estado_corto", delimiter: null }],
    };
    const pickSpy = vi.spyOn(bridge, "pickTransformRecipe")
      .mockResolvedValueOnce({ version: 1, name: "Receta completa", savedAt: "2026-08-14T12:00:00Z", recipe: fullRecipe })
      .mockResolvedValueOnce({ version: 1, name: "Otra receta", savedAt: "2026-08-14T12:01:00Z", recipe: { ...fullRecipe, renames: [{ from: "estado", to: "otro" }] } })
      .mockResolvedValueOnce(null);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe");
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(false);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));

    expect(await screen.findByDisplayValue("Receta completa")).toBeInTheDocument();
    expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("situacion");
    expect(screen.getByLabelText("Nombres de columnas divididas")).toHaveValue("estado_base, zona");
    expect(screen.getByLabelText("Nombre de extracción 1")).toHaveValue("estado_corto");
    expect(applySpy).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));
    await waitFor(() => expect(confirmSpy).toHaveBeenCalledOnce());
    expect(screen.getByLabelText("Nombre de la receta")).toHaveValue("Receta completa");
    expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("situacion");
    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));
    await waitFor(() => expect(pickSpy).toHaveBeenCalledTimes(3));
    expect(screen.getByLabelText("Nombre de la receta")).toHaveValue("Receta completa");
    expect(applySpy).not.toHaveBeenCalled();
  });

  it("presenta inline los errores al cargar una receta", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.23.0", platform: "windows" });
    mockDatasetLoad({ fileName: "datos.csv", fileSizeBytes: 10, rowCount: 1, columnCount: 1, columns: [{ name: "dato", dataType: "String" }], rows: [["a"]] });
    vi.spyOn(bridge, "pickTransformRecipe").mockRejectedValue(new Error("JSON inválido"));
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se pudo completar la operación: JSON inválido");
  });

  it("confirma filtros AND y combina una columna calculada en la misma receta", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.16.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "pedidos.csv", fileSizeBytes: 300, rowCount: 20, columnCount: 3,
      columns: [{ name: "total", dataType: "Float64" }, { name: "estado", dataType: "String" }, { name: "categoria", dataType: "String" }],
      rows: [["10", "activo-norte", "A"]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: { ...original, rowCount: 12, columnCount: 3 },
      changed: true,
      renamedColumnCount: 0, convertedColumnCount: 0, parsedDateColumnCount: 0,
      removedRowCount: 8, calculatedColumnCount: 1,
      replacedCellCount: 0, droppedColumnCount: 0,
      splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0,
      groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    expect(screen.getByText(/comparaciones numéricas estrictas/)).toHaveTextContent(/literales ISO 8601/);
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir filtro AND" }));
    fireEvent.change(screen.getByLabelText("Columna del filtro 1"), { target: { value: "estado" } });
    fireEvent.change(screen.getByLabelText("Operador del filtro 1"), { target: { value: "not_null" } });
    expect(screen.getByLabelText("Valor del filtro 1")).toBeDisabled();
    fireEvent.click(screen.getByRole("checkbox", { name: "Crear una columna en esta receta" }));
    fireEvent.change(screen.getByLabelText("Nombre de la columna calculada"), { target: { value: "doble" } });
    fireEvent.change(screen.getByLabelText("Columna para calcular"), { target: { value: "total" } });
    fireEvent.change(screen.getByLabelText("Operación calculada"), { target: { value: "multiply" } });
    fireEvent.change(screen.getByLabelText("Valor fijo del cálculo"), { target: { value: "2" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Añadir búsqueda y reemplazo" }));
    fireEvent.change(screen.getByLabelText("Columna para buscar"), { target: { value: "estado" } });
    fireEvent.change(screen.getByLabelText("Texto a buscar"), { target: { value: " " } });
    expect(screen.getByLabelText("Texto de reemplazo")).toHaveValue("");
    fireEvent.click(screen.getByRole("checkbox", { name: "Dividir una columna" }));
    fireEvent.change(screen.getByLabelText("Columna para dividir"), { target: { value: "estado" } });
    fireEvent.change(screen.getByLabelText("Delimitador para dividir"), { target: { value: "-" } });
    fireEvent.change(screen.getByLabelText("Nombres de columnas divididas"), { target: { value: "estado_base, zona" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Combinar columnas" }));
    const mergeGroup = screen.getByRole("group", { name: "Columnas para combinar" });
    fireEvent.click(within(mergeGroup).getByRole("checkbox", { name: "estado" }));
    fireEvent.click(within(mergeGroup).getByRole("checkbox", { name: "categoria" }));
    fireEvent.change(screen.getByLabelText("Nombre de columna combinada"), { target: { value: "estado_categoria" } });
    fireEvent.change(screen.getByLabelText("Separador para combinar"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Eliminar las columnas originales" }));
    const applyRecipeButton = screen.getByRole("button", { name: "Aplicar receta" });
    applyRecipeButton.focus();
    fireEvent.click(applyRecipeButton);
    let dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    expect(within(dialog).getByText(/1 filtro sobre 20 filas/)).toBeInTheDocument();
    expect(within(dialog).getByText(/En total se eliminarán 2 columnas originales/)).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Cancelar" })).toHaveFocus();
    expect(applySpy).not.toHaveBeenCalled();
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(applyRecipeButton).toHaveFocus();
    expect(applySpy).not.toHaveBeenCalled();
    fireEvent.click(applyRecipeButton);
    dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirmar y aplicar" }));
    expect(applySpy).toHaveBeenCalledOnce();
    expect(applySpy).toHaveBeenCalledWith(expect.objectContaining({
      filters: [{ column: "estado", operator: "not_null", value: null }],
      calculatedColumn: { name: "doble", source: "total", operation: "multiply", operand: { kind: "literal", value: "2" } },
      findReplace: { scope: "column", column: "estado", find: " ", replace: "", regex: false },
      keepColumns: null,
      splitColumn: { source: "estado", delimiter: "-", names: ["estado_base", "zona"], dropSource: false },
      mergeColumns: { sources: ["estado", "categoria"], name: "estado_categoria", separator: "", dropSources: true },
      outlierTreatments: [],
      groupSummary: null,
      contactNormalizations: [], textExtractions: [],
    }), null);
  });

  it("actualiza columnas de texto por conversiones y confirma dropSource por sí solo", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.18.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "tipos.csv", fileSizeBytes: 100, rowCount: 3, columnCount: 2,
      columns: [{ name: "codigo", dataType: "Int64" }, { name: "descripcion", dataType: "String" }],
      rows: [["1", "A-B"]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe");
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");

    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "codigo" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir conversión" }));
    fireEvent.change(screen.getByLabelText("Columna para convertir 2"), { target: { value: "descripcion" } });
    fireEvent.change(screen.getByLabelText("Tipo destino 2"), { target: { value: "integer" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Dividir una columna" }));
    const source = screen.getByLabelText("Columna para dividir");
    expect(within(source).getByRole("option", { name: "codigo" })).toBeInTheDocument();
    expect(within(source).queryByRole("option", { name: "descripcion" })).not.toBeInTheDocument();

    fireEvent.change(source, { target: { value: "codigo" } });
    fireEvent.change(screen.getByLabelText("Delimitador para dividir"), { target: { value: " " } });
    fireEvent.change(screen.getByLabelText("Nombres de columnas divididas"), { target: { value: "parte_1, parte_2" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Eliminar la columna original" }));
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));

    const dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    expect(within(dialog).getByText(/En total se eliminarán 1 columnas originales/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(applySpy).not.toHaveBeenCalled();
  });

  it("actualiza columnas numéricas por casts y confirma tratamientos de outliers", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.19.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "metricas.csv", fileSizeBytes: 100, rowCount: 10, columnCount: 3,
      columns: [{ name: "importe", dataType: "String" }, { name: "cantidad", dataType: "Int64" }, { name: "nota", dataType: "Float64" }],
      rows: [["10", "2", "9"]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe");
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "importe" } });
    fireEvent.change(screen.getByLabelText("Tipo destino 1"), { target: { value: "decimal" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir conversión" }));
    fireEvent.change(screen.getByLabelText("Columna para convertir 2"), { target: { value: "cantidad" } });
    fireEvent.change(screen.getByLabelText("Tipo destino 2"), { target: { value: "string" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir regla" }));
    const target = screen.getByLabelText("Columna de valores atípicos 1");
    expect(within(target).getByRole("option", { name: "importe" })).toBeInTheDocument();
    expect(within(target).queryByRole("option", { name: "cantidad" })).not.toBeInTheDocument();
    fireEvent.change(target, { target: { value: "importe" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir regla" }));
    fireEvent.change(screen.getByLabelText("Columna de valores atípicos 2"), { target: { value: "nota" } });
    fireEvent.change(screen.getByLabelText("Acción para valores atípicos 2"), { target: { value: "drop" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    let dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    expect(within(dialog).getByText(/Se limitarán valores atípicos en 1 columna./)).toBeInTheDocument();
    expect(within(dialog).getByText(/eliminar filas atípicas detectadas en 1 columna./)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(applySpy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirmar y aplicar" }));
    expect(applySpy).toHaveBeenCalledWith(expect.objectContaining({ outlierTreatments: [{ column: "importe", action: "cap" }, { column: "nota", action: "drop" }] }), null);
  });

  it("no crea historial cuando el tratamiento IQR no encuentra outliers", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.19.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "estable.csv", fileSizeBytes: 100, rowCount: 4, columnCount: 1,
      columns: [{ name: "valor", dataType: "Float64" }], rows: [["1"], ["2"], ["3"], ["4"]],
    };
    mockDatasetLoad(original);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState({ canUndo: false, canRedo: false, currentIndex: 0, entryCount: 1, entries: [{ id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: true }] }));
    vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: original,
      changed: false,
      renamedColumnCount: 0, convertedColumnCount: 0, parsedDateColumnCount: 0,
      removedRowCount: 0, calculatedColumnCount: 0, replacedCellCount: 0,
      droppedColumnCount: 0, splitColumnCount: 0, mergedColumnCount: 0,
      droppedSourceColumnCount: 0, adjustedOutlierCellCount: 0,
      outlierRemovedRowCount: 0, outlierColumnCount: 1,
      groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir regla" }));
    fireEvent.change(screen.getByLabelText("Columna de valores atípicos 1"), { target: { value: "valor" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    const dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Confirmar y aplicar" }));

    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText("La receta no produjo cambios en el dataset.")).toBeInTheDocument();
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toHaveAttribute("aria-disabled", "true");
  });

  it("confirma y aplica un resumen agrupado respetando tipos efectivos", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.20.0", platform: "windows" });
    const original: DatasetPreview = {
      fileName: "ventas.csv", fileSizeBytes: 120, rowCount: 6, columnCount: 3,
      columns: [{ name: "region", dataType: "String" }, { name: "importe", dataType: "String" }, { name: "nota", dataType: "String" }], rows: [["Norte", "10", "A"]],
    };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: { ...original, rowCount: 2, columnCount: 3 }, renamedColumnCount: 0,
      changed: true,
      convertedColumnCount: 1, parsedDateColumnCount: 0, removedRowCount: 0,
      calculatedColumnCount: 0, replacedCellCount: 0, droppedColumnCount: 0,
      splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0,
      groupCount: 2, aggregatedColumnCount: 2, collapsedRowCount: 4,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "importe" } });
    fireEvent.change(screen.getByLabelText("Tipo destino 1"), { target: { value: "decimal" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Sustituir las filas por un resumen" }));
    const keys = screen.getByRole("group", { name: "Columnas para definir los grupos" });
    fireEvent.click(within(keys).getByRole("checkbox", { name: "region" }));
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir cálculo" }));
    fireEvent.change(screen.getByLabelText("Columna para el cálculo 1"), { target: { value: "importe" } });
    expect(within(screen.getByLabelText("Cálculo 1")).getByRole("option", { name: "Suma" })).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Cálculo 1"), { target: { value: "sum" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir cálculo" }));
    fireEvent.change(screen.getByLabelText("Columna para el cálculo 2"), { target: { value: "nota" } });
    fireEvent.change(screen.getByLabelText("Cálculo 2"), { target: { value: "count_unique" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    const dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    expect(within(dialog).getByText(/resumen de 1 clave y 2 agregaciones sobre 6 filas/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(applySpy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirmar y aplicar" }));
    expect(applySpy).toHaveBeenCalledWith(expect.objectContaining({ groupSummary: { groupBy: ["region"], aggregations: [{ column: "importe", operation: "sum" }, { column: "nota", operation: "count_unique" }] } }), null);
    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText(/resumen de 2 grupos con 2 agregaciones/)).toBeInTheDocument();
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toBeEnabled();
  });

  it("combina contacto y extracción textual con tipos efectivos", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.21.0", platform: "windows" });
    const original: DatasetPreview = { fileName: "clientes.csv", fileSizeBytes: 80, rowCount: 2, columnCount: 2, columns: [{ name: "correo", dataType: "String" }, { name: "codigo", dataType: "Int64" }], rows: [[" A@B.COM ", "12-34"]] };
    mockDatasetLoad(original);
    const applySpy = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset: { ...original, columnCount: 3 }, renamedColumnCount: 0, convertedColumnCount: 1,
      changed: true,
      parsedDateColumnCount: 0, removedRowCount: 0, calculatedColumnCount: 0, replacedCellCount: 0,
      droppedColumnCount: 0, splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0,
      groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 1, normalizedContactColumnCount: 1, extractedColumnCount: 1,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "codigo" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir contacto" }));
    fireEvent.change(screen.getByLabelText("Columna de contacto 1"), { target: { value: "correo" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir extracción" }));
    const source = screen.getByLabelText("Columna de extracción 1");
    expect(within(source).getByRole("option", { name: "codigo" })).toBeInTheDocument();
    fireEvent.change(source, { target: { value: "codigo" } });
    fireEvent.change(screen.getByLabelText("Texto que extraer 1"), { target: { value: "before" } });
    fireEvent.change(screen.getByLabelText("Nombre de extracción 1"), { target: { value: "prefijo" } });
    fireEvent.change(screen.getByLabelText("Separador para extraer texto 1"), { target: { value: "-" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    const dialog = screen.getByRole("alertdialog", { name: "Confirmar cambios de alto impacto" });
    expect(within(dialog).getByText(/normalizarán valores de contacto en 1 columna./)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(applySpy).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Confirmar y aplicar" }));
    expect(applySpy).toHaveBeenCalledWith(expect.objectContaining({ contactNormalizations: [{ column: "correo", kind: "email" }], textExtractions: [{ source: "codigo", kind: "before", name: "prefijo", delimiter: "-" }] }), null);
    expect(within(await screen.findByLabelText("Resultado del último cambio")).getByText(/1 contacto normalizado en 1 columna y 1 columna extraída/)).toBeInTheDocument();
  });

  it("muestra el estado degradado del historial entregado por Rust", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.22.0", platform: "windows" });
    const dataset: DatasetPreview = { fileName: "sin-snapshots.csv", fileSizeBytes: 20, rowCount: 1, columnCount: 1, columns: [{ name: "valor", dataType: "String" }], rows: [["A"]] };
    mockDatasetLoad(dataset);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState({
      canUndo: false, canRedo: false, snapshotsEnabled: false,
      degradedReason: "No hay espacio disponible para snapshots.", currentIndex: 0,
      entryCount: 1, entries: [{ id: null, index: 0, label: "Dataset cargado", isCurrent: true }],
    }));
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    expect(screen.getByRole("note")).toHaveTextContent("No hay espacio disponible para snapshots.");
    expect(within(openHistory()).getByRole("button", { name: "Deshacer" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByRole("button", { name: "Rehacer" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.queryByText("Ver versiones (1)")).not.toBeInTheDocument();
  });

  it("mantiene la compuerta de exportación y presenta éxito, cancelación y errores", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "entrega.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 1,
      columns: [{ name: "valor", dataType: "String" }], rows: [["A"], ["B"]],
    };
    mockDatasetLoad(dataset);
    const exportSpy = vi.spyOn(bridge, "exportDataset").mockResolvedValue({
      fileName: "entrega.zip",
      fileSizeBytes: 2048,
      format: "Paquete Columnia",
      protectedColumnCount: 0,
      protectedColumns: [],
      replacedControlCellCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), {
      target: { value: "bundle" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Exportar Paquete Columnia" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Copia lista" })).toBeInTheDocument());
    expect(screen.getByText(/^entrega\.zip · Paquete Columnia · /)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Entregar" })).toHaveAttribute("aria-description", "Completada");
    expect(exportSpy).toHaveBeenCalledWith("bundle", [], true, expect.anything(), "none");

    exportSpy.mockResolvedValueOnce(null);
    fireEvent.click(screen.getByRole("button", { name: "Exportar otra copia" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Copia lista" })).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Entregar" })).not.toHaveAttribute("aria-description", "Completada");

    exportSpy.mockRejectedValueOnce(new Error("Operación cancelada por el usuario."));
    fireEvent.click(screen.getByRole("button", { name: "Exportar Paquete Columnia" }));
    expect(await screen.findByText(/Exportación cancelada/)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    exportSpy.mockRejectedValueOnce(new Error("disco lleno"));
    fireEvent.click(screen.getByRole("button", { name: "Exportar Paquete Columnia" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("disco lleno"));
  });

  it("expone el estado web y la ficha local de licencia y privacidad", () => {
    renderAppWithHeaderConfirmation();
    expect(screen.getByText("Vista web · motor no conectado")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Licencia y privacidad"));
    const legalPanel = screen.getByRole("region", { name: "Licencia y privacidad de Columnia" });
    expect(within(legalPanel).getByText(/Solo se conecta a un servidor cuando lo eliges/)).toBeInTheDocument();
    expect(within(legalPanel).getByText(/para leer una tabla en Cargar \(conexión que solo lee, con confirmación\)/)).toBeInTheDocument();
    expect(within(legalPanel).getByText(/filas que el usuario elija enviar mediante una exportación ODBC explícita/)).toBeInTheDocument();
    expect(screen.getByText("Licencia", { selector: "h2" })).toBeInTheDocument();
  });

  it("mantiene exclusivos los paneles flotantes de la barra lateral", () => {
    renderAppWithHeaderConfirmation();
    const utilitiesSummary = screen.getByText("Preferencias y recursos");
    const legalSummary = screen.getByText("Licencia y privacidad");
    const utilitiesDetails = utilitiesSummary.closest("details");
    const legalDetails = legalSummary.closest("details");

    fireEvent.click(utilitiesSummary);
    expect(utilitiesDetails).toHaveAttribute("open");
    fireEvent.click(legalSummary);
    expect(utilitiesDetails).not.toHaveAttribute("open");
    expect(legalDetails).toHaveAttribute("open");
    fireEvent.click(utilitiesSummary);
    expect(utilitiesDetails).toHaveAttribute("open");
    expect(legalDetails).not.toHaveAttribute("open");
  });

  it.each(["Preferencias y recursos", "Licencia y privacidad"])("cierra el panel «%s» con Esc y devuelve el foco a su botón", (label) => {
    renderAppWithHeaderConfirmation();
    const summary = screen.getByText(label).closest("summary")!;
    const details = summary.closest("details");
    fireEvent.click(summary);
    expect(details).toHaveAttribute("open");
    fireEvent.keyDown(document, { key: "Escape" });
    expect(details).not.toHaveAttribute("open");
    expect(summary).toHaveFocus();
  });

  it("cierra el panel flotante con un clic fuera sin quitar el foco al control pulsado", () => {
    renderAppWithHeaderConfirmation();
    const summary = screen.getByText("Preferencias y recursos");
    const details = summary.closest("details");
    fireEvent.click(summary);
    expect(details).toHaveAttribute("open");
    const other = screen.getByText("Licencia y privacidad").closest("summary")!;
    other.focus();
    fireEvent.click(document.body);
    expect(details).not.toHaveAttribute("open");
    expect(summary).not.toHaveFocus();
  });

  it.each([
    { mutation: "join", outcome: "cancelled" },
    { mutation: "join", outcome: "error" },
    { mutation: "consolidate", outcome: "cancelled" },
    { mutation: "consolidate", outcome: "error" },
  ] as const)("preserva la comparación al cancelar o fallar $mutation ($outcome)", async ({ mutation, outcome }) => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "actual.csv",
      comparedFileName: "nuevo.csv",
      currentRowCount: 2,
      comparedRowCount: 2,
      commonRowCount: 1,
      currentOnlyRowCount: 1,
      comparedOnlyRowCount: 1,
      sharedColumns: ["id"],
      currentOnlyColumns: ["valor"],
      comparedOnlyColumns: [],
      schemaCompatible: true,
      keyColumns: ["id"],
      matchedKeyCount: 1,
      currentOnlyKeyCount: 1,
      comparedOnlyKeyCount: 0,
      conflictingKeyCount: 0,
      duplicateKeyCount: 0,
      conflicts: [],
      conflictOffset: 0,
      conflictsTruncated: false,
      canConsolidate: true,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    };
    vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    let rejectMutation!: (reason: unknown) => void;
    const mutationPromise = new Promise<DatasetPreview>((_resolve, reject) => {
      rejectMutation = reject;
    });
    const consolidateSpy = vi.spyOn(bridge, "adoptConsolidatedDataset").mockReturnValue(
      mutation === "consolidate" ? mutationPromise : Promise.resolve(dataset),
    );
    const joinSpy = vi.spyOn(bridge, "joinDataset").mockReturnValue(
      mutation === "join" ? mutationPromise : Promise.resolve(dataset),
    );
    const cancelSpy = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    const combine = await compareAndCombineInPrepare();
    const startLabel = mutation === "join" ? "Unir con nuevo.csv" : "Añadir 0 filas nuevas";
    fireEvent.click(within(combine).getByRole("button", { name: startLabel }));
    await waitFor(() => expect(mutation === "join" ? joinSpy : consolidateSpy).toHaveBeenCalledOnce());
    // The join reuses the compared file: it is not asked again.
    if (mutation === "join") expect(joinSpy).toHaveBeenCalledWith(["id"], "inner", true);

    const cancelLabel = mutation === "join" ? "Cancelar unión" : "Cancelar consolidación";
    const waitingLabel = mutation === "join" ? "Esperando unión…" : "Esperando consolidación…";
    expect(screen.getByRole("button", { name: cancelLabel })).toBeEnabled();
    expect(screen.getByRole("button", { name: waitingLabel })).toHaveAttribute("aria-disabled", "true");
    expect(within(combine).getByText(/^Comparado con/)).toBeInTheDocument();

    if (outcome === "cancelled") {
      fireEvent.click(screen.getByRole("button", { name: cancelLabel }));
      expect(cancelSpy).toHaveBeenCalledWith("reviewMutation");
      expect(await screen.findByRole("button", {
        name: mutation === "join" ? "Cancelando unión…" : "Cancelando consolidación…",
      })).toHaveAttribute("aria-disabled", "true");
    }

    await act(async () => {
      rejectMutation(outcome === "cancelled"
        ? "Operación cancelada por el usuario."
        : new Error("fallo de publicación"));
      await mutationPromise.catch(() => undefined);
    });

    expect(within(combine).getByText(/^Comparado con/)).toHaveTextContent("nuevo.csv");
    if (outcome === "cancelled") {
      expect(await screen.findByRole("button", { name: startLabel })).not.toHaveAttribute("aria-disabled");
    } else {
      expect(await screen.findByText(mutation === "join"
        ? "No se pudo unir: fallo de publicación"
        : "No se pudieron añadir las filas: fallo de publicación")).toBeInTheDocument();
    }
    if (outcome === "error") expect(cancelSpy).not.toHaveBeenCalled();
  });

  it("cancela la resolución de conflictos sin publicar cambios y permite reintentar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "actual.csv",
      comparedFileName: "nuevo.csv",
      currentRowCount: 2,
      comparedRowCount: 2,
      commonRowCount: 1,
      currentOnlyRowCount: 1,
      comparedOnlyRowCount: 0,
      sharedColumns: ["id", "valor"],
      currentOnlyColumns: [],
      comparedOnlyColumns: [],
      schemaCompatible: true,
      keyColumns: ["id"],
      matchedKeyCount: 1,
      currentOnlyKeyCount: 0,
      comparedOnlyKeyCount: 0,
      conflictingKeyCount: 1,
      duplicateKeyCount: 0,
      conflicts: [{
        key: ["1"],
        cells: [{ column: "valor", current: "A", compared: "Z" }],
      }],
      conflictOffset: 0,
      conflictsTruncated: false,
      canConsolidate: false,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    };
    vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    let rejectResolution!: (reason: unknown) => void;
    const resolutionPromise = new Promise<DatasetPreview>((_resolve, reject) => {
      rejectResolution = reject;
    });
    const resolvedDataset = { ...dataset, fileName: "resuelto.csv" };
    const resolveSpy = vi.spyOn(bridge, "resolveDatasetConflicts")
      .mockReturnValueOnce(resolutionPromise)
      .mockResolvedValueOnce(resolvedDataset);
    const cancelSpy = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    const combine = await compareAndCombineInPrepare();
    const useCompared = () => within(within(combine).getByRole("radiogroup", { name: "valor" })).getByRole("radio", { name: /Otro archivo/ });
    fireEvent.click(useCompared());
    fireEvent.click(within(combine).getByRole("button", { name: "Resolver conflictos" }));
    await waitFor(() => expect(resolveSpy).toHaveBeenCalledWith([
      { action: "useSource", conflictIndex: 0, column: "valor", source: "compared" },
    ]));
    expect(screen.getByRole("button", { name: "Cancelar resolución" })).toBeEnabled();
    expect(screen.getByText("Resolviendo los conflictos. Puedes cancelar mientras se calcula el resultado.", {
      selector: 'p[role="status"]',
    })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cancelar resolución" }));
    expect(cancelSpy).toHaveBeenCalledWith("reviewMutation");
    expect(await screen.findByRole("button", { name: "Cancelando resolución…" })).toHaveAttribute("aria-disabled", "true");
    await act(async () => {
      rejectResolution(new Error("Operación cancelada por el usuario."));
      await resolutionPromise.catch(() => undefined);
    });

    expect(await screen.findByText("actual.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(within(combine).getByText(/^Comparado con/)).toHaveTextContent("nuevo.csv");
    expect(useCompared()).toBeChecked();
    expect(screen.getByRole("button", { name: "Resolver conflictos" })).not.toHaveAttribute("aria-disabled");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Resolver conflictos" }));
    await waitFor(() => expect(resolveSpy).toHaveBeenCalledTimes(2));
    expect(resolveSpy).toHaveBeenLastCalledWith([
      { action: "useSource", conflictIndex: 0, column: "valor", source: "compared" },
    ]);
    expect(await screen.findByText("resuelto.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
  });

  it("mantiene exclusión mutua hasta que termina una cancelación tardía", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    const joinedDataset: DatasetPreview = { ...dataset, fileName: "unido.csv" };
    const secondJoinedDataset: DatasetPreview = { ...dataset, fileName: "unido-segundo.csv" };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "actual.csv",
      comparedFileName: "nuevo.csv",
      currentRowCount: 2,
      comparedRowCount: 2,
      commonRowCount: 1,
      currentOnlyRowCount: 1,
      comparedOnlyRowCount: 0,
      sharedColumns: ["id"],
      currentOnlyColumns: ["valor"],
      comparedOnlyColumns: [],
      schemaCompatible: true,
      keyColumns: ["id"],
      matchedKeyCount: 1,
      currentOnlyKeyCount: 1,
      comparedOnlyKeyCount: 0,
      conflictingKeyCount: 0,
      duplicateKeyCount: 0,
      conflicts: [],
      conflictOffset: 0,
      conflictsTruncated: false,
      canConsolidate: true,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    };
    const compareSpy = vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    let resolveJoin!: (value: DatasetPreview) => void;
    const joinPromise = new Promise<DatasetPreview>((resolve) => {
      resolveJoin = resolve;
    });
    const joinSpy = vi.spyOn(bridge, "joinDataset")
      .mockReturnValueOnce(joinPromise)
      .mockResolvedValue(secondJoinedDataset);
    let resolveCancellation!: () => void;
    const cancellationPromise = new Promise<void>((resolve) => {
      resolveCancellation = resolve;
    });
    const cancelSpy = vi.spyOn(bridge, "cancelOperation").mockReturnValue(cancellationPromise);

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    const combine = await compareAndCombineInPrepare();
    await waitFor(() => expect(compareSpy).toHaveBeenCalledOnce());

    fireEvent.click(within(combine).getByRole("button", { name: "Unir con nuevo.csv" }));
    await waitFor(() => expect(joinSpy).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByRole("button", { name: "Cancelar unión" }));
    expect(cancelSpy).toHaveBeenCalledWith("reviewMutation");

    await act(async () => {
      resolveJoin(joinedDataset);
      await joinPromise;
    });
    expect(await screen.findByText("unido.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();

    // Preparar stays: the joined dataset is a step of its history.
    expect(screen.getByRole("heading", { name: "Limpia tus datos" })).toBeInTheDocument();
    const compareButton = within(combine).getByRole("button", { name: "Comparar con otro archivo" });
    expect(compareButton).toBeDisabled();
    fireEvent.click(compareButton);
    expect(compareSpy).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveCancellation();
      await cancellationPromise;
    });
    const compareButtonAfterCancellation = within(combine).getByRole("button", { name: "Comparar con otro archivo" });
    expect(compareButtonAfterCancellation).toBeEnabled();
    fireEvent.click(within(combine).getByRole("checkbox", { name: /id/ }));
    fireEvent.click(compareButtonAfterCancellation);
    await waitFor(() => expect(compareSpy).toHaveBeenCalledTimes(2));
    fireEvent.click(await within(combine).findByRole("button", { name: "Unir con nuevo.csv" }));
    await waitFor(() => expect(joinSpy).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("unido-segundo.csv", { selector: ".dataset-bar__name" })).toBeInTheDocument();
  });

  it("Datos y análisis compara y descarta; Limpiar consolida y une con el archivo ya comparado", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "actual.csv",
      comparedFileName: "nuevo.csv",
      currentRowCount: 2,
      comparedRowCount: 2,
      commonRowCount: 1,
      currentOnlyRowCount: 1,
      comparedOnlyRowCount: 1,
      sharedColumns: ["id"],
      currentOnlyColumns: ["valor"],
      comparedOnlyColumns: [],
      schemaCompatible: true,
      keyColumns: ["id"],
      matchedKeyCount: 1,
      currentOnlyKeyCount: 1,
      comparedOnlyKeyCount: 0,
      conflictingKeyCount: 0,
      duplicateKeyCount: 0,
      conflicts: [],
      conflictOffset: 0,
      conflictsTruncated: false,
      canConsolidate: true,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    };
    const compareSpy = vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    vi.spyOn(bridge, "adoptConsolidatedDataset").mockResolvedValue(dataset);
    const joinSpy = vi.spyOn(bridge, "joinDataset").mockResolvedValue(dataset);
    vi.spyOn(bridge, "exportDataset").mockResolvedValue({
      fileName: "actual.zip",
      fileSizeBytes: 2048,
      format: "Paquete Columnia",
      protectedColumnCount: 0,
      protectedColumns: [],
      replacedControlCellCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await findProposal();
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), { target: { value: "bundle" } });
    fireEvent.click(screen.getByRole("button", { name: "Exportar Paquete Columnia" }));
    await screen.findByRole("heading", { name: "Copia lista" });
    expect(screen.getByRole("button", { name: "Entregar" })).toHaveAttribute("aria-description", "Completada");
    await switchPhase("Datos y análisis");
    fireEvent.click(screen.getByText("Comparar con otro archivo", { selector: "summary span" }));
    fireEvent.click(screen.getByRole("checkbox", { name: /id/ }));
    fireEvent.click(screen.getByRole("button", { name: "Comparar con otro archivo" }));
    await waitFor(() => expect(compareSpy).toHaveBeenCalledWith(["id"], { numericTolerance: false, ignoreCase: false, trimSpaces: false }));
    expect(screen.getByText("nuevo.csv")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Añadir \d+ filas? nuevas?$/ })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Descartar comparación" }));
    await waitFor(() => expect(bridge.clearDatasetComparison).toHaveBeenCalled());

    const combine = await compareAndCombineInPrepare();
    fireEvent.click(within(combine).getByRole("button", { name: "Añadir 0 filas nuevas" }));
    await waitFor(() => expect(bridge.adoptConsolidatedDataset).toHaveBeenCalledOnce());
    expect(screen.getByRole("button", { name: "Entregar" })).not.toHaveAttribute("aria-description", "Completada");
    // The result says what happened, next to the history's «Deshacer».
    expect(await screen.findByRole("group", { name: "Resultado del último cambio" }))
      .toHaveTextContent("Filas nuevas de «nuevo.csv» añadidas: quedan 2 filas y 2 columnas.");

    fireEvent.click(within(combine).getByRole("checkbox", { name: /id/ }));
    fireEvent.click(within(combine).getByRole("button", { name: "Comparar con otro archivo" }));
    fireEvent.click(await within(combine).findByRole("radio", { name: /\(left\)/ }));
    fireEvent.click(within(combine).getByRole("button", { name: "Unir con nuevo.csv" }));
    await waitFor(() => expect(joinSpy).toHaveBeenCalledWith(["id"], "left", true));
  });

  it("conserva la comparación tras una corrección mientras exista su clave, y dice por qué la descarta", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "actual.csv", comparedFileName: "nuevo.csv", currentRowCount: 2, comparedRowCount: 2,
      commonRowCount: 1, currentOnlyRowCount: 1, comparedOnlyRowCount: 1, sharedColumns: ["id", "valor"],
      currentOnlyColumns: [], comparedOnlyColumns: [], schemaCompatible: true, keyColumns: ["id"],
      matchedKeyCount: 1, currentOnlyKeyCount: 1, comparedOnlyKeyCount: 1, conflictingKeyCount: 0,
      duplicateKeyCount: 0, conflicts: [], conflictOffset: 0, conflictsTruncated: false, canConsolidate: true,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
      comparedSourceNote: "Se leyó con la primera fila como encabezado y sin convenciones de importación.",
    };
    vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    const clearSpy = vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    const refreshSpy = vi.spyOn(bridge, "refreshDatasetComparison").mockResolvedValue({ ...comparison, comparedOnlyKeyCount: 3 });
    vi.spyOn(bridge, "undoLastChange")
      .mockResolvedValueOnce({ dataset, history: historyState({ canUndo: true, canRedo: true }), message: "Se deshizo el último cambio." })
      .mockResolvedValueOnce({
        dataset: { ...dataset, columnCount: 1, columns: [{ name: "valor", dataType: "String" }], rows: [["A"], ["B"]] },
        history: historyState({ canUndo: false, canRedo: true, currentIndex: 0 }),
        message: "Se deshizo el último cambio.",
      });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Datos y análisis");
    const combine = await compareAndCombineInPrepare();
    expect(within(combine).getByText(/^Comparado con/)).toHaveTextContent("1 fila nueva");

    const history = openHistory();
    const clearsBefore = clearSpy.mock.calls.length;
    fireEvent.click(within(history).getByRole("button", { name: "Deshacer" }));
    // Computed again against the new data, without asking for the file.
    await waitFor(() => expect(refreshSpy).toHaveBeenCalledOnce());
    expect(await within(combine).findByText(/^Comparado con/)).toHaveTextContent("3 filas nuevas");
    expect(clearSpy).toHaveBeenCalledTimes(clearsBefore);

    fireEvent.click(within(history).getByRole("button", { name: "Deshacer" }));
    await openToolWhenIdle("Combinar con otro archivo");
    expect(await within(combine).findByRole("note")).toHaveTextContent(
      "La comparación con nuevo.csv se descartó porque cambió la columna clave id.",
    );
    expect(refreshSpy).toHaveBeenCalledOnce();
    await waitFor(() => expect(clearSpy).toHaveBeenCalled());
  });

  it("«Deshacer» de una combinación recupera la receta que la combinación descartó, y «Rehacer» la vuelve a apartar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "actual.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const loaded = historyState({ canUndo: false, currentIndex: 0, entryCount: 1, entries: [{ id: "v0", index: 0, label: "Dataset cargado", isCurrent: true }] });
    const combined = historyState({
      canUndo: true, currentIndex: 1, entryCount: 2,
      entries: [{ id: "v0", index: 0, label: "Dataset cargado", isCurrent: false }, { id: "v1", index: 1, label: "Consolidar filas", isCurrent: true }],
    });
    const undone = { ...combined, canUndo: false, canRedo: true, currentIndex: 0, entries: combined.entries.map((entry) => ({ ...entry, isCurrent: entry.index === 0 })) };
    let currentHistory: HistoryState = loaded;
    vi.spyOn(bridge, "getHistoryState").mockImplementation(async () => currentHistory);
    vi.spyOn(bridge, "compareDataset").mockResolvedValue({
      currentFileName: "actual.csv", comparedFileName: "nuevo.csv", currentRowCount: 2, comparedRowCount: 2,
      commonRowCount: 1, currentOnlyRowCount: 1, comparedOnlyRowCount: 1, sharedColumns: ["id", "valor"],
      currentOnlyColumns: [], comparedOnlyColumns: [], schemaCompatible: true, keyColumns: ["id"],
      matchedKeyCount: 1, currentOnlyKeyCount: 1, comparedOnlyKeyCount: 1, conflictingKeyCount: 0,
      duplicateKeyCount: 0, conflicts: [], conflictOffset: 0, conflictsTruncated: false, canConsolidate: true,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    });
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    vi.spyOn(bridge, "adoptConsolidatedDataset").mockImplementation(async () => {
      currentHistory = combined;
      return { ...dataset, rowCount: 3, rows: [["1", "A"], ["2", "B"], ["3", "C"]] };
    });
    vi.spyOn(bridge, "undoLastChange").mockResolvedValue({ dataset, history: undone, message: "Se deshizo «Consolidar filas»." });
    vi.spyOn(bridge, "redoLastChange").mockResolvedValue({
      dataset: { ...dataset, rowCount: 3, rows: [["1", "A"], ["2", "B"], ["3", "C"]] }, history: combined, message: "Se rehízo «Consolidar filas».",
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    openTool("Transformar columnas");
    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "valor" } });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "importe" } });

    await switchPhase("Datos y análisis");
    const combine = await compareAndCombineInPrepare();
    expect(within(combine).getByText(/«Deshacer» vuelve a las filas de antes y recupera lo descartado/)).toBeInTheDocument();
    fireEvent.click(within(combine).getByRole("button", { name: "Añadir 1 fila nueva" }));
    expect(await screen.findByRole("group", { name: "Resultado del último cambio" })).toHaveTextContent("Filas nuevas de «nuevo.csv» añadidas");
    openTool("Transformar columnas");
    expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("");

    fireEvent.click(within(openHistory()).getByRole("button", { name: "Deshacer" }));
    await openToolWhenIdle("Transformar columnas");
    await waitFor(() => expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("importe"));
    expect(screen.getByLabelText("Columna para renombrar 1")).toHaveValue("valor");
    // Back at the loaded data, Preparar is no longer marked as done.
    expect(screen.getByRole("button", { name: "Limpiar" })).not.toHaveAttribute("aria-description", "Completada");

    fireEvent.click(within(openHistory()).getByRole("button", { name: "Rehacer" }));
    await openToolWhenIdle("Transformar columnas");
    await waitFor(() => expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue(""));
  });

  it("protege el historial reciente, precarga etapas y permite reintentar el catálogo", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    const listProjects = vi.spyOn(bridge, "listProjects")
      .mockRejectedValueOnce(new Error("catálogo temporalmente no disponible"))
      .mockResolvedValue({ projects: [], recoveryCandidate: null });
    const pick = vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue(null);
    localStorage.setItem("columnia.recent-datasets", JSON.stringify([
      { id: "recent-1", fileName: "C:\\datos\\ventas.csv", format: "csv", lastOpenedAt: 2 },
      { id: "recent-2", fileName: "clientes.json", format: "json", lastOpenedAt: 1 },
    ]));

    renderAppWithHeaderConfirmation();
    fireEvent.click(await screen.findByRole("radio", { name: /^Proyecto/ }));
    await waitFor(() => expect(
      screen.getAllByRole("alert").some((alert) => alert.textContent?.includes("catálogo temporalmente")),
    ).toBe(true));
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
    await waitFor(() => expect(listProjects).toHaveBeenCalledTimes(2));

    fireEvent.mouseEnter(screen.getByRole("button", { name: "Cargar" }));
    fireEvent.focus(screen.getByRole("button", { name: "Limpiar" }));
    fireEvent.mouseEnter(screen.getByRole("button", { name: "Entregar" }));
    fireEvent.click(screen.getByText("Preferencias y recursos"));
    fireEvent.click(screen.getByRole("radio", { name: /^Archivo/ }));
    fireEvent.click(screen.getAllByRole("button", { name: /^Buscar en el equipo: / })[0]);
    await waitFor(() => expect(pick).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByRole("button", { name: "Quitar ventas.csv del historial" }));
    fireEvent.click(screen.getByRole("button", { name: "Limpiar historial" }));
    expect(screen.queryByRole("heading", { name: "Archivos recientes" })).not.toBeInTheDocument();
    localStorage.removeItem("columnia.recent-datasets");
  });

  it("muestra un error del motor y limpia la conexión sin filtrar el mensaje", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockRejectedValue(new Error("motor no disponible"));
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);

    render(<App />);
    expect(await screen.findByText("Error del motor: motor no disponible")).toHaveAttribute("role", "alert");
  });

  it("Cargar muestra el motivo del fallo del motor y los pasos a seguir, no «desde la aplicación de escritorio»", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockRejectedValue(new Error("motor no disponible"));
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);

    render(<App />);
    const notice = (await screen.findByText(/El motor de Columnia no responde: motor no disponible/)).closest(".notice--error");
    expect(notice).toHaveAttribute("role", "alert");
    expect(notice).toHaveTextContent("Cierra y vuelve a abrir Columnia. Si se repite, crea un informe de diagnóstico en Preferencias.");
    expect(screen.queryByText(/desde la aplicación de escritorio/)).not.toBeInTheDocument();
  });

  it("en la vista previa del navegador Cargar sigue pidiendo la aplicación de escritorio, sin error del motor", () => {
    render(<App />);
    expect(screen.getByText(/Usa la aplicación de escritorio de Columnia/)).toBeInTheDocument();
    expect(screen.queryByText(/El motor de Columnia no responde/)).not.toBeInTheDocument();
  });

  it("normaliza un rechazo no tipado al inicializar el motor", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockRejectedValue("motor no disponible");
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);

    render(<App />);
    expect(await screen.findByText("Error del motor: motor no disponible")).toHaveAttribute("role", "alert");
  });

  it("tolera un selector cancelado y permite reintentar una muestra delimitada", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);
    const pick = vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue(null);
    const preview = vi.spyOn(bridge, "previewDelimitedHeaderReview")
      .mockRejectedValueOnce(new Error("muestra ilegible"))
      .mockResolvedValueOnce(defaultDelimitedHeaderReview());
    vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue({
      fileName: "muestra.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "value", dataType: "String" }], rows: [["ok"]],
    });

    render(<App />);
    await chooseFile("Elegir archivo");
    await waitFor(() => expect(pick).toHaveBeenCalledOnce());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    pick.mockResolvedValueOnce({
      selectionId: "retry-selection", fileName: "muestra.csv", fileSizeBytes: 32,
      format: "csv", sheets: [], defaultSheetId: null, isCompressedContainer: false,
      resourceEstimate: resourceEstimate(32),
    });
    await chooseFile("Elegir archivo");
    const dialog = await screen.findByRole("dialog", { name: "Revisar encabezados de muestra.csv" });
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("muestra ilegible");
    fireEvent.click(within(dialog).getByRole("button", { name: "Reintentar muestra" }));
    await waitFor(() => expect(preview).toHaveBeenCalledTimes(2));
    expect(await within(dialog).findByText("Con primera fila como encabezado")).toBeInTheDocument();
  });

  it("permite cancelar la inspección de un libro antes de cargarlo", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue({
      selectionId: "workbook-cancel", fileName: "ventas.xlsx", fileSizeBytes: 1024,
      format: "excel", sheets: [{ id: "0", name: "Ventas", hidden: false, mergedCellCount: 0 }], defaultSheetId: "0",
      isCompressedContainer: false, resourceEstimate: resourceEstimate(1024),
    });
    let resolveSheets!: (value: { id: string; name: string; hidden: boolean; mergedCellCount: number }[]) => void;
    vi.spyOn(bridge, "inspectWorkbookSheets").mockReturnValue(new Promise((resolve) => { resolveSheets = resolve; }));
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    const discard = vi.spyOn(bridge, "discardDatasetSelection").mockResolvedValue(undefined);

    render(<App />);
    await chooseFile("Elegir archivo");
    const cancelButton = await screen.findByRole("button", { name: "Cancelar inspección" });
    fireEvent.click(cancelButton);
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("load"));
    await waitFor(() => expect(discard).toHaveBeenCalledWith("workbook-cancel"));
    expect(screen.queryByRole("button", { name: "Cancelar inspección" })).not.toBeInTheDocument();
    resolveSheets([{ id: "0", name: "Ventas", hidden: false, mergedCellCount: 0 }]);
  });

  it("confirma el preflight de una fuente source-backed antes de materializarla", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listSampleDatasets").mockResolvedValue([]);
    const source = {
      selectionId: "json-source", fileName: "ventas.json", fileSizeBytes: 512 * 1024 * 1024,
      format: "json" as const, sheets: [], defaultSheetId: null, isCompressedContainer: false,
      resourceEstimate: resourceEstimate(512 * 1024 * 1024, "sourceBacked"),
    };
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue(source);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState());
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [],
    });
    const load = vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue({
      fileName: "ventas.json", fileSizeBytes: source.fileSizeBytes, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    });

    render(<App />);
    await chooseFile("Elegir archivo");
    const dialog = await screen.findByRole("dialog", { name: "Revisar importación de ventas.json" });
    expect(within(dialog).getByText(/Por bloques, desde el disco/)).toBeInTheDocument();
    // UX-08: the schema is reviewed on its own; one click loads it.
    fireEvent.click(await within(dialog).findByRole("button", { name: "Cargar archivo" }));
    expect(await screen.findByText("ventas.json", { selector: ".dataset-bar__name" })).toBeInTheDocument();
    expect(load).toHaveBeenCalledWith("json-source", null, null, expect.any(Function), null, null, null);
  });

  it("cancela una página de vista previa y muestra el fallo al reintentarlo", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "paginas.csv", fileSizeBytes: 128, rowCount: 75, columnCount: 1,
      columns: [{ name: "city", dataType: "String" }], rows: [["Santo Domingo"]],
    };
    mockDatasetLoad(dataset);
    let resolvePage!: (value: { offset: number; rows: (string | null)[][] }) => void;
    const page = vi.spyOn(bridge, "getDatasetPage").mockReturnValue(new Promise((resolve) => { resolvePage = resolve; }));
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Datos y análisis");
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(await screen.findByRole("button", { name: "Cancelar carga" }));
    expect(cancel).toHaveBeenCalledWith("datasetPage");
    resolvePage({ offset: 50, rows: [["Puerto Plata"]] });
    await waitFor(() => expect(screen.getByRole("button", { name: "Siguiente" })).toBeEnabled());

    page.mockRejectedValueOnce(new Error("página no disponible"));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("página no disponible");
  });

  it("exporta a una base remota después del preflight y conserva el contrato del destino", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "remoto.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    };
    vi.spyOn(bridge, "listDatabaseDrivers").mockResolvedValue(["PostgreSQL Unicode(x64)"]);
    mockDatasetLoad(dataset);
    vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue({
      kind: "postgresql", schema: "public", table: "dataset", tablePolicy: "create_only",
      tableExists: false, ready: true, issues: [],
    } satisfies RemoteExportPreflight);
    const exportSpy = vi.spyOn(bridge, "exportDatasetToDatabase").mockResolvedValue({
      fileName: "remoto", fileSizeBytes: 1, format: "PostgreSQL", protectedColumnCount: 0, protectedColumns: [], replacedControlCellCount: 0,
    });
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    // Entregar asks the destination first (2026-10-31).
    fireEvent.click(screen.getByRole("radio", { name: /^Otra base de datos/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), { target: { value: "postgresql" } });
    await waitFor(() => expect(screen.getByText("Controlador: PostgreSQL Unicode(x64).")).toBeInTheDocument());
    fireEvent.change(screen.getByLabelText("Servidor"), { target: { value: "localhost" } });
    fireEvent.change(screen.getByLabelText("Usuario"), { target: { value: "ana" } });
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await screen.findByText(/Comprobación previa completa/);
    fireEvent.click(screen.getByRole("button", { name: "Exportar a PostgreSQL" }));
    await waitFor(() => expect(exportSpy).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "postgresql", schema: "public", table: "remoto" }),
      [], true, expect.any(Function), "none",
    ));
  });

  it("permite revisar un perfil reutilizable en el diálogo unificado y aplicar la tarea", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    const { task, summary } = reusableTaskFixture();
    const { headerMode: _headerMode, ...jsonProfileBase } = task.importProfile;
    const jsonTask: ReusableTask = {
      ...task,
      importProfile: { ...jsonProfileBase, format: "json" },
    };
    const source = {
      selectionId: "profile-json", fileName: "perfil.json", fileSizeBytes: 64,
      format: "json" as const, sheets: [], defaultSheetId: null, isCompressedContainer: false,
      resourceEstimate: resourceEstimate(64),
    };
    const dataset: DatasetPreview = {
      fileName: "perfil.json", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    };
    vi.spyOn(bridge, "listProjects").mockResolvedValue({ projects: [], recoveryCandidate: null });
    vi.spyOn(bridge, "listReusableTasks").mockResolvedValue([summary]);
    vi.spyOn(bridge, "openReusableTask").mockResolvedValue(jsonTask);
    vi.spyOn(bridge, "pickDatasetSource").mockResolvedValue(source);
    vi.spyOn(bridge, "loadDatasetSelection").mockResolvedValue(dataset);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(historyState());
    vi.spyOn(bridge, "getDatasetProfile").mockResolvedValue({
      rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [],
    });
    const discard = vi.spyOn(bridge, "discardDatasetSelection").mockResolvedValue(undefined);

    render(<App />);
    fireEvent.click(await screen.findByText("Reutilizar una tarea"));
    fireEvent.change(await screen.findByLabelText("Tarea guardada"), { target: { value: summary.id } });
    await screen.findByText("Configuración que se reutilizará");
    fireEvent.click(screen.getByRole("button", { name: "Usar en la próxima importación" }));
    await screen.findByText(/La tarea “Cierre recurrente” se usará en la próxima importación/);
    await chooseFile("Elegir archivo");
    const profileDialog = await screen.findByRole("dialog", { name: "Revisar importación de perfil.json" });
    expect(within(profileDialog).getByRole("heading", { name: "Perfil de importación guardado" }).parentElement)
      .toHaveTextContent("Se usará el perfil de “Cierre recurrente”");
    fireEvent.click(await within(profileDialog).findByRole("button", { name: "Cargar archivo" }));
    expect(await screen.findByRole("heading", { name: "Limpia tus datos" })).toBeInTheDocument();
    expect(bridge.loadDatasetSelection).toHaveBeenLastCalledWith(
      "profile-json", null, null, expect.any(Function), {
        ...jsonTask.importProfile,
        dateConvention: "unresolved",
        numberConvention: "unresolved",
      }, null, null,
    );

    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    await chooseFile("Elegir otro archivo");
    const secondProfileDialog = await screen.findByRole("dialog", { name: "Revisar importación de perfil.json" });
    fireEvent.click(await within(secondProfileDialog).findByRole("button", { name: "Cargar archivo" }));
    await waitFor(() => expect(bridge.loadDatasetSelection).toHaveBeenCalledTimes(2));
    await screen.findByRole("heading", { name: "Limpia tus datos" });
    fireEvent.click(screen.getByRole("button", { name: "Cargar" }));
    await chooseFile("Elegir otro archivo");
    const cancelledProfileDialog = await screen.findByRole("dialog", { name: "Revisar importación de perfil.json" });
    fireEvent.click(within(cancelledProfileDialog).getByRole("button", { name: "Cancelar" }));
    await waitFor(() => expect(discard).toHaveBeenCalledWith("profile-json"));
  });

  it("cambia páginas de conflictos y presenta el error de la página remota", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "conflictos.csv", fileSizeBytes: 128, rowCount: 2, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "valor", dataType: "String" }],
      rows: [["1", "A"], ["2", "B"]],
    };
    mockDatasetLoad(dataset);
    const comparison = {
      currentFileName: "conflictos.csv", comparedFileName: "nuevo.csv", currentRowCount: 2,
      comparedRowCount: 2, commonRowCount: 2, currentOnlyRowCount: 0, comparedOnlyRowCount: 0,
      sharedColumns: ["id", "valor"], currentOnlyColumns: [], comparedOnlyColumns: [],
      schemaCompatible: true, keyColumns: ["id"], matchedKeyCount: 2, currentOnlyKeyCount: 0,
      comparedOnlyKeyCount: 0, conflictingKeyCount: 3, duplicateKeyCount: 0,
      conflicts: [{ key: ["1"], cells: [{ column: "valor", current: "A", compared: "Z" }] }],
      conflictOffset: 0, conflictsTruncated: true, canConsolidate: false,
      options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
    };
    vi.spyOn(bridge, "compareDataset").mockResolvedValue(comparison);
    vi.spyOn(bridge, "clearDatasetComparison").mockResolvedValue(undefined);
    const nextPage = vi.spyOn(bridge, "getDatasetConflictPage")
      .mockResolvedValueOnce({ offset: 1, conflicts: [{ key: ["2"], cells: [{ column: "valor", current: "B", compared: "Y" }] }], hasNext: true })
      .mockRejectedValueOnce(new Error("página de conflictos no disponible"));

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    const combine = await compareAndCombineInPrepare();
    const useCompared = () => within(within(combine).getByRole("radiogroup", { name: "valor" })).getByRole("radio", { name: /Otro archivo/ });
    fireEvent.click(useCompared());
    // Under a loaded machine the button can still be busy for a moment.
    const nextButton = screen.getByRole("button", { name: "Siguientes conflictos" });
    await waitFor(() => expect(nextButton).toBeEnabled());
    fireEvent.click(nextButton);
    await waitFor(() => expect(nextPage).toHaveBeenCalledWith(1, 50));
    expect(await screen.findByText("Conflictos 2–2 de 3")).toBeInTheDocument();
    fireEvent.click(useCompared());
    fireEvent.click(screen.getByRole("button", { name: "Siguientes conflictos" }));
    await waitFor(() => expect(
      screen.getAllByRole("alert").some((alert) => alert.textContent?.includes("página de conflictos no disponible")),
    ).toBe(true));
  });

  it("permite moverse entre fases mientras el análisis de calidad sigue en curso", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.26.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "grande.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    });
    let resolveProfile!: (value: DatasetProfile) => void;
    vi.spyOn(bridge, "getDatasetProfile").mockReturnValue(new Promise((resolve) => { resolveProfile = resolve; }));
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await waitFor(() => expect(bridge.getDatasetProfile).toHaveBeenCalled());

    // A long analysis used to disable every phase button with no visible reason.
    await switchPhase("Cargar");
    const toReview = screen.getByRole("button", { name: "Continuar a Limpiar" });
    expect(toReview).toBeEnabled();
    // Cargar carries its own «Continuar a Limpiar» by the dataset name; the footer does not repeat it.
    expect(toReview.closest("header")).toHaveClass("phase-header");
    expect(screen.queryByLabelText("Navegación entre etapas")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Elegir otro archivo" })).toHaveClass("secondary-action");
    fireEvent.click(toReview);
    expect(await screen.findByRole("heading", { name: "Limpia tus datos" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeInTheDocument();
    await act(async () => {
      resolveProfile({ rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [] });
    });
  });

  it("muestra el error al rechazar la cancelación del diagnóstico activo", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "1.25.0", platform: "windows" });
    const dataset: DatasetPreview = {
      fileName: "diagnostico.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    };
    mockDatasetLoad(dataset);
    let resolveProfile!: (value: DatasetProfile) => void;
    vi.spyOn(bridge, "getDatasetProfile").mockReturnValue(new Promise((resolve) => { resolveProfile = resolve; }));
    const analyzeProfile = bridge.getDatasetProfile;
    const cancel = vi.spyOn(bridge, "cancelOperation").mockRejectedValue(new Error("cancelación rechazada"));
    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await waitFor(() => expect(analyzeProfile).toHaveBeenCalled());
    const cancelButton = await screen.findByRole("button", { name: "Cancelar" });
    fireEvent.click(cancelButton);
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("profile"));
    expect(await screen.findByRole("alert")).toHaveTextContent("cancelación rechazada");
    resolveProfile({ rowCount: 1, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0, columns: [] });
  });

  it("abre la consulta SQL sobre el dataset activo y se cierra con el botón o con Esc", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "consultas.csv", fileSizeBytes: 64, rowCount: 1, columnCount: 2,
      columns: [{ name: "id", dataType: "Int64" }, { name: "nombre", dataType: "String" }],
      rows: [["1", "Ana"]],
    });

    renderAppWithHeaderConfirmation();
    expect(screen.queryByRole("button", { name: "Consulta SQL" })).not.toBeInTheDocument();
    await chooseFile("Elegir archivo");
    const open = await screen.findByRole("button", { name: "Consulta SQL" });
    fireEvent.mouseEnter(open);
    fireEvent.focus(open);
    fireEvent.click(open);

    const drawer = await screen.findByRole("dialog", { name: "Consulta SQL" });
    expect(drawer).toHaveTextContent("Consulta consultas.csv sin modificarlo.");
    // AUD-053: the drawer reads h2 -> h3, with no skipped level.
    expect(within(drawer).getByRole("heading", { level: 2, name: "Consulta SQL" })).toBeInTheDocument();
    expect(await within(drawer).findByRole("heading", { level: 3, name: "Consulta SQL" })).toBeInTheDocument();
    expect(within(drawer).queryByRole("heading", { level: 4, name: "Consulta SQL" })).not.toBeInTheDocument();
    fireEvent.click(within(drawer).getByRole("button", { name: "Cerrar" }));
    expect(screen.queryByRole("dialog", { name: "Consulta SQL" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Consulta SQL" }));
    fireEvent.keyDown(await screen.findByRole("dialog", { name: "Consulta SQL" }), { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Consulta SQL" })).not.toBeInTheDocument();
  });

  it("vuelve de una vista a Limpiar desde el pie y precarga Entregar", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "etapas.csv", fileSizeBytes: 32, rowCount: 1, columnCount: 1,
      columns: [{ name: "id", dataType: "Int64" }], rows: [["1"]],
    });

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await switchPhase("Limpiar");
    const footer = screen.getByLabelText("Navegación entre etapas");
    const next = within(footer).getByRole("button", { name: "Continuar a Entregar" });
    fireEvent.mouseEnter(next);
    fireEvent.focus(next);

    await switchPhase("Datos y análisis");
    fireEvent.click(screen.getByRole("button", { name: "Volver a Limpiar" }));
    expect(await screen.findByRole("heading", { name: "Limpia tus datos" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Volver a Limpiar" })).not.toBeInTheDocument();
  });

  it("pide cancelar la exportación en curso y muestra si la cancelación falla", async () => {
    Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
    vi.spyOn(bridge, "getAppInfo").mockResolvedValue({ name: "Columnia", version: "0.57.0", platform: "windows" });
    mockDatasetLoad({
      fileName: "ventas.csv", fileSizeBytes: 128, rowCount: 1, columnCount: 1,
      columns: [{ name: "total", dataType: "Int64" }], rows: [["100"]],
    });
    let resolveExport!: (value: null) => void;
    vi.spyOn(bridge, "exportDataset").mockReturnValue(new Promise<null>((resolve) => { resolveExport = resolve; }));
    const cancel = vi.spyOn(bridge, "cancelOperation").mockRejectedValue(new Error("ya terminó"));

    renderAppWithHeaderConfirmation();
    await chooseFile("Elegir archivo");
    await screen.findByText("ventas.csv", { selector: ".dataset-bar__name" });
    await switchPhase("Entregar");
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    fireEvent.click(screen.getByRole("button", { name: "Exportar CSV para Excel" }));

    fireEvent.click(await screen.findByRole("button", { name: "Cancelar" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("export"));
    expect(await screen.findByText(/ya terminó/)).toBeInTheDocument();
    // The export is still running, so the person can try again.
    expect(screen.getByRole("button", { name: "Cancelar" })).toBeEnabled();
    resolveExport(null);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Cancelar" })).not.toBeInTheDocument());
  });
});
