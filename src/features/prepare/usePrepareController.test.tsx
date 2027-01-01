import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as bridge from "../../bridge";
import type { DatasetPreview, HistoryState, ReusableTaskExceptionPolicy, TransformRecipeResult } from "../../bridge";
import { EMPTY_HISTORY } from "./prepareModel";
import { taskCleaning, unrepeatedChanges } from "../load/taskDraft";
import { usePrepareController } from "./usePrepareController";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const dataset: DatasetPreview = {
  fileName: "datos.csv",
  fileSizeBytes: 10,
  rowCount: 2,
  columnCount: 1,
  columns: [{ name: "nombre", dataType: "String" }],
  rows: [["Ana"], ["Ana"]],
};

const history: HistoryState = {
  ...EMPTY_HISTORY,
  canUndo: true,
  entryCount: 2,
  currentIndex: 1,
  entries: [
    { id: "history-test-0", index: 0, label: "Dataset cargado", isCurrent: false },
    { id: "history-test-1", index: 1, label: "Eliminar duplicados", isCurrent: true },
  ],
};

const NO_DECISIONS = { cleaning: { accepted: [], declined: [], dateOrders: [], normalizeColumnNames: false } };

function ControllerHarness({
  onDatasetChanged,
  onProfileInvalidated,
  onDeliveryInvalidated,
  activeDataset = dataset,
  exceptionPolicy,
}: {
  onDatasetChanged: (next: DatasetPreview) => void;
  onProfileInvalidated: () => void;
  onDeliveryInvalidated: () => void;
  activeDataset?: DatasetPreview | null;
  exceptionPolicy?: ReusableTaskExceptionPolicy | null;
}) {
  const controller = usePrepareController({
    activeDataset,
    exceptionPolicy,
    onDatasetChanged,
    onProfileInvalidated,
    onDeliveryInvalidated,
  });
  return <>
    <button type="button" onClick={controller.applyDuplicateRemoval}>Duplicar</button>
    <button type="button" onClick={controller.applyNearDuplicateRemoval}>Parecidos</button>
    <button type="button" onClick={controller.applyEmptyRowRemoval}>Filas vacías</button>
    <button type="button" onClick={controller.applyConstantColumnRemoval}>Constantes</button>
    <button type="button" onClick={controller.applyEmptyColumnRemoval}>Vacías</button>
    <button type="button" onClick={controller.applyHighNullColumnRemoval}>Alta nulidad</button>
    <button type="button" onClick={controller.applyIdentifierColumnRemoval}>Identificadores</button>
    <button type="button" onClick={controller.applyPersonalColumnRemoval}>Personales</button>
    <button type="button" onClick={controller.applyPersonalValueMasking}>Proteger personales</button>
    <button type="button" onClick={controller.applyDateParsing}>Fechas</button>
    <button type="button" onClick={controller.applyNumericCast}>Números</button>
    <button type="button" onClick={controller.applyBooleanNormalization}>Booleanos</button>
    <button type="button" onClick={controller.applyEncodingFix}>Codificación</button>
    <button type="button" onClick={controller.applyInvalidTypeCleanup}>Tipos incompatibles</button>
    <button type="button" onClick={controller.applyMissingValueImputation}>Imputar</button>
    <button type="button" onClick={controller.applyCategoricalImputation}>Categorías</button>
    <button type="button" onClick={controller.applyOutlierImputation}>Outliers</button>
    <button type="button" onClick={controller.applyOutlierCapping}>Capear</button>
    <button type="button" onClick={controller.applyOutlierRemoval}>Eliminar atípicos</button>
    <button type="button" onClick={controller.applyRowAudit}>Auditoría</button>
    <button type="button" onClick={controller.applyColumnNormalization}>Columnas</button>
    <button type="button" onClick={() => controller.trimText()}>Recortar</button>
    <button type="button" onClick={() => controller.normalizeText(["nombre"], true)}>Texto</button>
    <button type="button" onClick={() => controller.applyRecommendedCorrections({
      trimText: true,
      normalizeSentinels: true,
      normalizeColumnNames: true,
      removeDuplicates: true,
    }, NO_DECISIONS)}>Recomendadas</button>
    <button type="button" onClick={() => controller.applyRecommendedCorrections({
      trimText: false,
      normalizeSentinels: false,
      normalizeColumnNames: false,
      removeDuplicates: false,
      castColumns: ["Quantity"],
    }, NO_DECISIONS)}>Solo tipos</button>
    <button type="button" onClick={() => controller.applyStructuralTransforms({
      renames: [], casts: [], dateParses: [], filters: [], calculatedColumn: null,
      findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
      outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
    })}>Receta</button>
    <button type="button" onClick={() => controller.applyRecommendedCorrections({
      trimText: true, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false,
    }, {
      cleaning: { accepted: [{ change: "trim", columns: [] }], declined: [], dateOrders: [], normalizeColumnNames: false },
      first: [{ change: "totalRows", columns: [] }, { change: "encoding", columns: ["ciudad"] }, { change: "emptyColumns", columns: ["notas"] }],
    })}>Limpieza completa</button>
    <button type="button" onClick={() => controller.applyRecommendedCorrections({
      trimText: false, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false,
    }, {
      cleaning: { accepted: [], declined: ["trim", "duplicates"], dateOrders: [], normalizeColumnNames: false },
      first: [{ change: "totalRows", columns: [] }],
    })}>Solo totales</button>
    <button type="button" onClick={() => void controller.undoChange()}>Deshacer controlador</button>
    <button type="button" onClick={() => void controller.undoChange(2)}>Deshacer los dos</button>
    <button type="button" onClick={() => void controller.redoChange(2)}>Rehacer los dos</button>
    <button type="button" onClick={() => controller.applyRecommendedCorrections({
      trimText: true, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false,
    }, { cleaning: { accepted: [{ change: "trim", columns: [] }], declined: ["impute"], dateOrders: [], normalizeColumnNames: false }, recipe: { version: 2, name: "Cierre", savedAt: "2026-12-30T10:00:00Z", recipe: {
      renames: [{ from: "nombre", to: "cliente" }], casts: [], dateParses: [], filters: [], calculatedColumn: null,
      findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
      outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
    } } })}>Repetir tarea</button>
    <span data-testid="task-cleaning">{JSON.stringify({ cleaning: taskCleaning(controller.steps), recipe: controller.recipeApplied, unrepeated: unrepeatedChanges(controller.steps, controller.historyStatus) })}</span>
    <button type="button" onClick={() => void controller.redoChange()}>Rehacer controlador</button>
    <button type="button" onClick={controller.cancelCurrent}>Cancelar preparación</button>
    <button type="button" onClick={controller.resetChangeStatus}>Limpiar estado</button>
    <span data-testid="change-unchanged">{controller.changeStatus.kind === "applied" ? String(controller.changeStatus.unchanged ?? false) : ""}</span>
    <output data-testid="change-status">{controller.changeStatus.kind === "applied" || controller.changeStatus.kind === "cancelled" ? controller.changeStatus.message : controller.changeStatus.kind}</output>
    {controller.changeStatus.kind === "error" && <p>{controller.changeStatus.message}</p>}
    <span data-testid="cancel-requested">
      {controller.changeStatus.kind === "working" && controller.changeStatus.cancelRequested ? "sí" : "no"}
    </span>
    <span data-testid="history-index">{controller.historyStatus.currentIndex}</span>
    <span data-testid="history-snapshots">{controller.historyStatus.snapshotsEnabled ? "activo" : "desactivado"}</span>
  </>;
}

describe("usePrepareController", () => {
  describe("repetir una tarea", () => {
    const cleaned = { ...dataset, fileName: "limpio.csv" };
    const final = { ...dataset, fileName: "final.csv" };
    const twoSteps = {
      ...history, currentIndex: 2, entryCount: 3, entries: [
        { id: "v0", index: 0, label: "Dataset original", isCurrent: false },
        { id: "v1", index: 1, label: "Correcciones", isCurrent: false },
        { id: "v2", index: 2, label: "Receta", isCurrent: true },
      ],
    };
    const corrections = {
      dataset: cleaned, changedCellCount: 2, mergedCellCount: 0, removedRowCount: 0, renamedColumnCount: 0, typedColumnCount: 0,
      nullifiedCellCount: 0, datedColumnCount: 0, imputedCellCount: 0,
    } as unknown as Awaited<ReturnType<typeof bridge.applySafeCorrections>>;
    const state = () => JSON.parse(screen.getByTestId("task-cleaning").textContent ?? "{}") as Record<string, unknown>;

    it("aplica limpieza y receta con un clic, publica una vez y se deshacen juntas", async () => {
      vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue(corrections);
      const recipe = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
        dataset: final, changed: true, renamedColumnCount: 1, convertedColumnCount: 0, parsedDateColumnCount: 0, removedRowCount: 0, calculatedColumnCount: 0,
        replacedCellCount: 0, droppedColumnCount: 0, splitColumnCount: 0, mergedColumnCount: 0, droppedSourceColumnCount: 0,
        adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0, outlierColumnCount: 0, groupCount: 0, aggregatedColumnCount: 0,
        collapsedRowCount: 0, normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
      });
      vi.spyOn(bridge, "getHistoryState").mockResolvedValue(twoSteps);
      const onDatasetChanged = vi.fn();
      render(<ControllerHarness onDatasetChanged={onDatasetChanged} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Repetir tarea" }));
      await waitFor(() => expect(state().recipe).toBe(true));
      expect(recipe).toHaveBeenCalledOnce();
      expect(onDatasetChanged).toHaveBeenCalledExactlyOnceWith(final);
      expect(state()).toEqual({
        cleaning: { accepted: [{ change: "trim", columns: [] }], declined: ["impute"], dateOrders: [], normalizeColumnNames: false, recipeFirst: false },
        recipe: true,
        unrepeated: [],
      });

      const undone = (currentIndex: number) => ({
        dataset, message: "Deshecho", history: {
          ...twoSteps, currentIndex, canUndo: currentIndex > 0,
          entries: twoSteps.entries.map((entry) => ({ ...entry, isCurrent: entry.index === currentIndex })),
        },
      });
      const undo = vi.spyOn(bridge, "undoLastChange").mockResolvedValueOnce(undone(1)).mockResolvedValueOnce(undone(0));
      fireEvent.click(screen.getByRole("button", { name: "Deshacer los dos" }));
      await waitFor(() => expect(state().recipe).toBe(false));
      expect(undo).toHaveBeenCalledTimes(2);
      expect(state().cleaning).toBeNull();
      expect(screen.getByTestId("change-status")).toHaveTextContent("Se deshicieron los cambios aplicados juntos.");

      const redo = vi.spyOn(bridge, "redoLastChange")
        .mockResolvedValueOnce({ ...undone(1), history: { ...undone(1).history, canRedo: true } })
        .mockResolvedValueOnce(undone(2));
      fireEvent.click(screen.getByRole("button", { name: "Rehacer los dos" }));
      await waitFor(() => expect(state().recipe).toBe(true));
      expect(redo).toHaveBeenCalledTimes(2);
      expect(screen.getByTestId("change-status")).toHaveTextContent("Se rehicieron los cambios aplicados juntos.");
    });

    it("si la receta falla, conserva la limpieza y lo dice", async () => {
      vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue(corrections);
      vi.spyOn(bridge, "applyTransformRecipe").mockRejectedValue(new Error("La columna 'nombre' no existe en el archivo abierto."));
      vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
      const onDatasetChanged = vi.fn();
      render(<ControllerHarness onDatasetChanged={onDatasetChanged} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Repetir tarea" }));
      expect(await screen.findByText(/Lo anterior se aplicó, pero la receta no: La columna 'nombre' no existe en el archivo abierto\./)).toBeInTheDocument();
      expect(onDatasetChanged).toHaveBeenCalledOnce();
      expect(state()).toMatchObject({ recipe: false, cleaning: { accepted: [{ change: "trim" }] } });
    });

    it("quita totales, acentos y columnas vacías antes que lo demás, en un solo resultado", async () => {
      const order: string[] = [];
      const says = <T,>(name: string, value: T) => async () => { order.push(name); return value; };
      vi.spyOn(bridge, "removeTotalRows").mockImplementation(says("totales", { dataset, affectedRowCount: 2 }));
      vi.spyOn(bridge, "fixEncodingValues").mockImplementation(says("acentos", { dataset, changedCellCount: 0 } as unknown as Awaited<ReturnType<typeof bridge.fixEncodingValues>>));
      vi.spyOn(bridge, "removeEmptyColumns").mockImplementation(says("vacías", { dataset, removedColumnCount: 1, removedColumns: ["notas"] } as unknown as Awaited<ReturnType<typeof bridge.removeEmptyColumns>>));
      vi.spyOn(bridge, "applySafeCorrections").mockImplementation(says("plan", corrections));
      vi.spyOn(bridge, "getHistoryState").mockResolvedValue({
        ...twoSteps, currentIndex: 3, entries: ["v0", "v1", "v2", "v3"].map((id, index) => ({ id, index, label: id, isCurrent: index === 3 })),
      });
      const onDatasetChanged = vi.fn();
      render(<ControllerHarness onDatasetChanged={onDatasetChanged} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Limpieza completa" }));
      await waitFor(() => expect(screen.getByTestId("change-status")).toHaveTextContent(/^2 filas de total quitadas\. 1 columna vacía quitada: notas\. Propuesta aplicada: 2 celdas actualizadas\.$/));
      expect(order).toEqual(["totales", "acentos", "vacías", "plan"]);
      expect(onDatasetChanged).toHaveBeenCalledExactlyOnceWith(cleaned);
      // What changed nothing is not a decision to repeat.
      expect(state()).toMatchObject({ unrepeated: [], cleaning: { accepted: [
        { change: "totalRows", columns: [] }, { change: "emptyColumns", columns: ["notas"] }, { change: "trim", columns: [] },
      ] } });
    });

    it("recuerda lo que no quisiste aunque solo se quiten los totales", async () => {
      vi.spyOn(bridge, "removeTotalRows").mockResolvedValue({ dataset, affectedRowCount: 1 });
      vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
      render(<ControllerHarness onDatasetChanged={vi.fn()} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Solo totales" }));
      await waitFor(() => expect(state().cleaning).toMatchObject({
        accepted: [{ change: "totalRows", columns: [] }], declined: ["trim", "duplicates"],
      }));
    });

    it("nombra los cambios sueltos que no se repetirán", async () => {
      vi.spyOn(bridge, "removeDuplicates").mockResolvedValue({ dataset, affectedRowCount: 1 });
      vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
      render(<ControllerHarness onDatasetChanged={vi.fn()} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
      fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
      await waitFor(() => expect(state()).toEqual({ cleaning: null, recipe: false, unrepeated: ["Eliminar duplicados"] }));
    });
  });

  it("envía la política de conversión junto con la receta", async () => {
    const exceptionPolicy: ReusableTaskExceptionPolicy = {
      version: 1,
      baseline: "lexical",
      schema: [{ name: "nombre", dataType: "String" }],
      conversions: [{ kind: "cast", column: "nombre", target: "integer", onInvalid: "nullify" }],
    };
    const result = {
      dataset,
      changed: true,
      renamedColumnCount: 0,
      convertedColumnCount: 1,
      parsedDateColumnCount: 0,
      removedRowCount: 0,
      calculatedColumnCount: 0,
      replacedCellCount: 0,
      droppedColumnCount: 0,
      splitColumnCount: 0,
      mergedColumnCount: 0,
      droppedSourceColumnCount: 0,
      adjustedOutlierCellCount: 0,
      outlierRemovedRowCount: 0,
      outlierColumnCount: 0,
      groupCount: 0,
      aggregatedColumnCount: 0,
      collapsedRowCount: 0,
      normalizedContactCellCount: 0,
      normalizedContactColumnCount: 0,
      extractedColumnCount: 0,
    } satisfies TransformRecipeResult;
    const apply = vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue(result);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    render(<ControllerHarness
      onDatasetChanged={vi.fn()}
      onProfileInvalidated={vi.fn()}
      onDeliveryInvalidated={vi.fn()}
      exceptionPolicy={exceptionPolicy}
    />);

    fireEvent.click(screen.getByRole("button", { name: "Receta" }));

    await waitFor(() => expect(apply).toHaveBeenCalledWith(expect.objectContaining({ casts: [], dateParses: [] }), exceptionPolicy));
  });

  it("solicita cancelar la preparación y muestra el resultado cancelado sin publicar una candidata", async () => {
    let rejectRemoval!: (error: Error) => void;
    const pendingRemoval = new Promise<Awaited<ReturnType<typeof bridge.removeDuplicates>>>((_, reject) => {
      rejectRemoval = reject;
    });
    const removeSpy = vi.spyOn(bridge, "removeDuplicates").mockReturnValue(pendingRemoval);
    const cancelSpy = vi.spyOn(bridge, "cancelOperation").mockResolvedValue();
    const onDatasetChanged = vi.fn();
    render(<ControllerHarness
      onDatasetChanged={onDatasetChanged}
      onProfileInvalidated={vi.fn()}
      onDeliveryInvalidated={vi.fn()}
    />);

    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar preparación" }));
    expect(cancelSpy).toHaveBeenCalledWith("prepare");
    expect(screen.getByTestId("cancel-requested")).toHaveTextContent("sí");

    rejectRemoval(new Error("Operación cancelada por el usuario."));
    await waitFor(() => expect(screen.getByTestId("change-status")).toHaveTextContent("Preparación cancelada."));
    expect(onDatasetChanged).not.toHaveBeenCalled();
    expect(removeSpy).toHaveBeenCalledOnce();
  });

  it("publica la corrección, invalida perfil/entrega y refresca historial", async () => {
    vi.spyOn(bridge, "removeDuplicates").mockResolvedValue({ dataset, affectedRowCount: 1 });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Se eliminó 1 fila duplicada adicional."));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
    expect(screen.getByTestId("history-index")).toHaveTextContent("1");
  });

  it("aplica el cambio con el historial reversible desactivado y lo refleja en el estado", async () => {
    vi.spyOn(bridge, "removeDuplicates").mockResolvedValue({ dataset, affectedRowCount: 3 });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue({ ...EMPTY_HISTORY, snapshotsEnabled: false });
    const onDatasetChanged = vi.fn();
    render(<ControllerHarness onDatasetChanged={onDatasetChanged} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Se eliminaron 3 filas duplicadas adicionales."));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    await waitFor(() => expect(screen.getByTestId("history-snapshots")).toHaveTextContent("desactivado"));
  });

  it("serializa las mutaciones hasta que termina la operación activa", async () => {
    let resolveRemoval!: (result: Awaited<ReturnType<typeof bridge.removeDuplicates>>) => void;
    const pendingRemoval = new Promise<Awaited<ReturnType<typeof bridge.removeDuplicates>>>((resolve) => {
      resolveRemoval = resolve;
    });
    const removeDuplicates = vi.spyOn(bridge, "removeDuplicates").mockReturnValue(pendingRemoval);
    const removeNearDuplicates = vi.spyOn(bridge, "removeNearDuplicates").mockResolvedValue({
      dataset,
      affectedRowCount: 0,
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    fireEvent.click(screen.getByRole("button", { name: "Parecidos" }));

    expect(removeDuplicates).toHaveBeenCalledOnce();
    expect(removeNearDuplicates).not.toHaveBeenCalled();

    resolveRemoval({ dataset, affectedRowCount: 1 });
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminó 1 fila duplicada adicional.",
    ));

    fireEvent.click(screen.getByRole("button", { name: "Parecidos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "No se detectaron duplicados parecidos adicionales.",
    ));
    expect(removeNearDuplicates).toHaveBeenCalledOnce();
    // The second removal found nothing, so the dataset is not published again.
    expect(callbacks.onDatasetChanged).toHaveBeenCalledOnce();
  });

  it("un cambio que no toca ninguna celda no ofrece Deshacer ni invalida el análisis ni la entrega", async () => {
    vi.spyOn(bridge, "trimTextValues").mockResolvedValue({
      dataset,
      affectedRowCount: 0,
      changedCellCount: 0,
      changedColumns: [],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    const { result } = renderHook(() => usePrepareController({ activeDataset: dataset, ...callbacks }));

    await act(() => result.current.trimText());

    expect(result.current.changeStatus).toMatchObject({
      kind: "applied",
      message: "No se encontraron valores que necesitaran esta corrección.",
      unchanged: true,
    });
    expect(callbacks.onDatasetChanged).not.toHaveBeenCalled();
    expect(callbacks.onProfileInvalidated).not.toHaveBeenCalled();
    expect(callbacks.onDeliveryInvalidated).not.toHaveBeenCalled();
  });

  it("publica la eliminación de parecidos y refresca el historial", async () => {
    vi.spyOn(bridge, "removeNearDuplicates").mockResolvedValue({ dataset, affectedRowCount: 1 });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Parecidos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminó 1 fila duplicada parecida.",
    ));
    expect(bridge.removeNearDuplicates).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("restaura dataset e historial al deshacer e invalida resultados derivados", async () => {
    vi.spyOn(bridge, "undoLastChange").mockResolvedValue({
      dataset,
      history: EMPTY_HISTORY,
      message: "Se deshizo el último cambio.",
    });
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Deshacer controlador" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Se deshizo el último cambio."));
    expect(bridge.undoLastChange).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("rehace un cambio y actualiza el estado del historial", async () => {
    vi.spyOn(bridge, "redoLastChange").mockResolvedValue({
      dataset,
      history: { ...history, canUndo: true, canRedo: false, currentIndex: 2 },
      message: "Se rehizo el último cambio.",
    });
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Rehacer controlador" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Se rehizo el último cambio."));
    expect(bridge.redoLastChange).toHaveBeenCalledOnce();
    expect(callbacks.onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(callbacks.onProfileInvalidated).toHaveBeenCalledOnce();
    expect(callbacks.onDeliveryInvalidated).toHaveBeenCalledOnce();
    expect(screen.getByTestId("history-index")).toHaveTextContent("2");
  });

  it("publica la eliminación de columnas constantes y sus nombres", async () => {
    vi.spyOn(bridge, "removeConstantColumns").mockResolvedValue({
      dataset,
      removedColumnCount: 2,
      removedColumns: ["pais", "segmento"],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Constantes" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminaron 2 columnas constantes: pais, segmento.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("publica la eliminación de columnas completamente vacías", async () => {
    vi.spyOn(bridge, "removeEmptyColumns").mockResolvedValue({
      dataset,
      removedColumnCount: 1,
      removedColumns: ["notas"],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Vacías" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminó 1 columna completamente vacía: notas.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("publica la eliminación de columnas con alta nulidad", async () => {
    vi.spyOn(bridge, "removeHighNullColumns").mockResolvedValue({
      dataset,
      removedColumnCount: 1,
      removedColumns: ["comentarios"],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Alta nulidad" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminó 1 columna con alta nulidad: comentarios.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("publica la eliminación de columnas identificadoras y refresca historial", async () => {
    vi.spyOn(bridge, "removeIdentifierColumns").mockResolvedValue({
      dataset,
      removedColumnCount: 1,
      removedColumns: ["customer_id"],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Identificadores" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se retiró 1 columna identificadora: customer_id.",
    ));
    expect(bridge.removeIdentifierColumns).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("publica la eliminación de columnas personales sin exponer sus nombres", async () => {
    vi.spyOn(bridge, "removePersonalColumns").mockResolvedValue({
      dataset,
      removedColumnCount: 3,
      removedColumns: ["email", "phone", "nombre"],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Personales" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se retiraron 3 columnas de datos personales.",
    ));
    expect(screen.getByRole("status")).not.toHaveTextContent("email");
    expect(bridge.removePersonalColumns).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("publica la máscara de valores personales con impacto agregado y reversión", async () => {
    vi.spyOn(bridge, "maskPersonalValues").mockResolvedValue({
      dataset,
      changedCellCount: 4,
      changedColumnCount: 2,
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Proteger personales" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se ocultaron 4 valores en 2 columnas: ahora dicen [REDACTED]. No se muestran nombres ni valores; el cambio puede revertirse desde el historial.",
    ));
    expect(bridge.maskPersonalValues).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("normaliza alias booleanos y publica el impacto por columna", async () => {
    vi.spyOn(bridge, "normalizeBooleanValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "activo", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Booleanos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se normalizaron 2 valores booleanos en: activo.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("interpreta fechas detectadas y publica el impacto por columna", async () => {
    vi.spyOn(bridge, "parseDateValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "fecha", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Fechas" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se interpretaron 2 valores de fecha en: fecha. Las columnas ambiguas se dejaron intactas y el cambio puede revertirse desde el historial.",
    ));
    expect(bridge.parseDateValues).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("corrige acentos mal leídos y publica el impacto", async () => {
    vi.spyOn(bridge, "fixEncodingValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "city", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Codificación" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se corrigieron acentos mal leídos en 2 celdas.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("convierte números detectados y publica el impacto por columna", async () => {
    vi.spyOn(bridge, "castNumericValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "amount", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Números" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se convirtieron 2 valores numéricos en: amount. Los identificadores y códigos con ceros iniciales se conservaron; el cambio puede revertirse desde el historial.",
    ));
    expect(bridge.castNumericValues).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("dice cuántas celdas dejó nulas la conversión numérica", async () => {
    vi.spyOn(bridge, "castNumericValues").mockResolvedValue({
      dataset,
      affectedRowCount: 95,
      changedCellCount: 95,
      changedColumns: [{ name: "importe", changedCellCount: 95, nullifiedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    render(<ControllerHarness onDatasetChanged={vi.fn()} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: "Números" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se convirtieron 95 valores numéricos en: importe. 2 celdas que no encajaban quedaron nulas (importe: 2).",
    ));
  });

  it("aparta valores incompatibles como nulos y publica el impacto", async () => {
    vi.spyOn(bridge, "nullifyInvalidTypeValues").mockResolvedValue({
      dataset,
      affectedRowCount: 1,
      changedCellCount: 1,
      changedColumns: [{ name: "fecha", changedCellCount: 1 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Tipos incompatibles" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se apartó 1 valor incompatible como nulo",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("imputa nulos de forma conservadora y publica el impacto", async () => {
    vi.spyOn(bridge, "imputeMissingValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "estado", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Imputar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se imputaron 2 valores nulos en: estado.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("imputa outliers por mediana y publica el impacto reversible", async () => {
    vi.spyOn(bridge, "imputeOutlierValues").mockResolvedValue({
      dataset,
      affectedRowCount: 1,
      changedCellCount: 1,
      changedColumns: [{ name: "total", changedCellCount: 1 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Outliers" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se reemplazó 1 valor atípico por la mediana en: total. El cambio puede revertirse desde el historial.",
    ));
    expect(bridge.imputeOutlierValues).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("limita outliers con IQR y publica el impacto reversible", async () => {
    vi.spyOn(bridge, "capOutlierValues").mockResolvedValue({
      dataset,
      affectedRowCount: 1,
      changedCellCount: 1,
      changedColumns: [{ name: "total", changedCellCount: 1 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Capear" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se limitó 1 valor atípico al límite del rango normal (regla IQR) en: total. El cambio puede revertirse desde el historial.",
    ));
    expect(bridge.capOutlierValues).toHaveBeenCalledOnce();
    expect(callbacks.onProfileInvalidated).toHaveBeenCalledOnce();
    expect(callbacks.onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("elimina filas atípicas con IQR y publica el impacto reversible", async () => {
    vi.spyOn(bridge, "dropOutlierValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "total", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Eliminar atípicos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se eliminaron 2 filas atípicas fuera del rango normal (regla IQR). El cambio puede revertirse desde el historial.",
    ));
    expect(bridge.dropOutlierValues).toHaveBeenCalledOnce();
    expect(callbacks.onProfileInvalidated).toHaveBeenCalledOnce();
    expect(callbacks.onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("completa nulos textuales como Desconocido y publica el impacto reversible", async () => {
    vi.spyOn(bridge, "imputeCategoricalValues").mockResolvedValue({
      dataset,
      affectedRowCount: 2,
      changedCellCount: 2,
      changedColumns: [{ name: "estado", changedCellCount: 2 }],
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Categorías" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Se completaron 2 nulos textuales como Desconocido en: estado. El cambio puede revertirse desde el historial.",
    ));
    expect(bridge.imputeCategoricalValues).toHaveBeenCalledOnce();
    expect(onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("activa la trazabilidad por fila y refresca historial", async () => {
    const auditedDataset = {
      ...dataset,
      columns: [...dataset.columns, { name: "_cambios", dataType: "String" }],
    };
    vi.spyOn(bridge, "enableRowAudit").mockResolvedValue({
      dataset: auditedDataset,
      affectedRowCount: 0,
    });
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const onProfileInvalidated = vi.fn();
    const onDeliveryInvalidated = vi.fn();
    render(<ControllerHarness {...{ onDatasetChanged, onProfileInvalidated, onDeliveryInvalidated }} />);

    fireEvent.click(screen.getByRole("button", { name: "Auditoría" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "La trazabilidad por fila está activa; los cambios futuros se anotarán en _cambios.",
    ));
    expect(onDatasetChanged).toHaveBeenCalledWith(auditedDataset);
    expect(onProfileInvalidated).toHaveBeenCalledOnce();
    expect(onDeliveryInvalidated).toHaveBeenCalledOnce();
  });

  it("cubre las rutas sin cambios de las correcciones y transformaciones", async () => {
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    vi.spyOn(bridge, "removeDuplicates").mockResolvedValue({ dataset, affectedRowCount: 0 });
    vi.spyOn(bridge, "removeNearDuplicates").mockResolvedValue({ dataset, affectedRowCount: 0 });
    vi.spyOn(bridge, "removeEmptyRows").mockResolvedValue({ dataset, affectedRowCount: 0 });
    vi.spyOn(bridge, "removeConstantColumns").mockResolvedValue({ dataset, removedColumnCount: 0, removedColumns: [] });
    vi.spyOn(bridge, "removeEmptyColumns").mockResolvedValue({ dataset, removedColumnCount: 0, removedColumns: [] });
    vi.spyOn(bridge, "removeHighNullColumns").mockResolvedValue({ dataset, removedColumnCount: 0, removedColumns: [], thresholdPercentage: 70 });
    vi.spyOn(bridge, "removeIdentifierColumns").mockResolvedValue({ dataset, removedColumnCount: 0, removedColumns: [] });
    vi.spyOn(bridge, "removePersonalColumns").mockResolvedValue({ dataset, removedColumnCount: 0, removedColumns: [] });
    vi.spyOn(bridge, "normalizeSentinelValues").mockResolvedValue({
      dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [],
    });
    vi.spyOn(bridge, "normalizeBooleanValues").mockResolvedValue({
      dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [],
    });
    vi.spyOn(bridge, "imputeMissingValues").mockResolvedValue({
      dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [],
    });
    vi.spyOn(bridge, "enableRowAudit").mockResolvedValue({ dataset, affectedRowCount: 0 });
    vi.spyOn(bridge, "normalizeColumnNames").mockResolvedValue({ dataset, renamedColumnCount: 0, renames: [] });
    vi.spyOn(bridge, "trimTextValues").mockResolvedValue({
      dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [],
    });
    vi.spyOn(bridge, "normalizeTextValues").mockResolvedValue({
      dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [],
    });
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset, changedCellCount: 0, affectedRowCount: 0, removedRowCount: 0, renamedColumnCount: 0, renames: [], typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
    });
    vi.spyOn(bridge, "applyTransformRecipe").mockResolvedValue({
      dataset, changed: false, renamedColumnCount: 0, convertedColumnCount: 0,
      parsedDateColumnCount: 0, removedRowCount: 0, calculatedColumnCount: 0,
      replacedCellCount: 0, droppedColumnCount: 0, splitColumnCount: 0, mergedColumnCount: 0,
      droppedSourceColumnCount: 0, adjustedOutlierCellCount: 0, outlierRemovedRowCount: 0,
      outlierColumnCount: 0, groupCount: 0, aggregatedColumnCount: 0, collapsedRowCount: 0,
      normalizedContactCellCount: 0, normalizedContactColumnCount: 0, extractedColumnCount: 0,
    });
    const callbacks = {
      onDatasetChanged: vi.fn(), onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Se eliminaron 0 filas duplicadas"));
    fireEvent.click(screen.getByRole("button", { name: "Parecidos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se detectaron duplicados parecidos"));
    fireEvent.click(screen.getByRole("button", { name: "Filas vacías" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se detectaron filas"));
    fireEvent.click(screen.getByRole("button", { name: "Constantes" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se eliminaron columnas constantes"));
    fireEvent.click(screen.getByRole("button", { name: "Vacías" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se eliminaron columnas vacías"));
    fireEvent.click(screen.getByRole("button", { name: "Alta nulidad" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se detectaron columnas con al menos 70 % de valores nulos"));
    fireEvent.click(screen.getByRole("button", { name: "Identificadores" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se detectaron columnas identificadoras"));
    fireEvent.click(screen.getByRole("button", { name: "Personales" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se detectaron columnas de datos personales"));
    fireEvent.click(screen.getByRole("button", { name: "Booleanos" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se encontraron alias booleanos"));
    fireEvent.click(screen.getByRole("button", { name: "Imputar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se encontraron nulos imputables"));
    fireEvent.click(screen.getByRole("button", { name: "Auditoría" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("no produjo cambios"));
    fireEvent.click(screen.getByRole("button", { name: "Columnas" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("ya estaban normalizados"));
    fireEvent.click(screen.getByRole("button", { name: "Recortar" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se encontraron valores"));
    fireEvent.click(screen.getByRole("button", { name: "Texto" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No se encontraron valores"));
    fireEvent.click(screen.getByRole("button", { name: "Recomendadas" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("ya cumplía"));
    expect(bridge.applySafeCorrections).toHaveBeenLastCalledWith({
      trimText: true,
      normalizeSentinels: true,
      normalizeColumnNames: true,
      removeDuplicates: true,
    }, expect.any(Function));
    fireEvent.click(screen.getByRole("button", { name: "Receta" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("no produjo cambios"));
  });

  it("marca un plan sin efecto con un campo, no por el texto del mensaje (FUN-46)", async () => {
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset, changedCellCount: 0, affectedRowCount: 0, removedRowCount: 0, renamedColumnCount: 0, renames: [], typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
    });
    render(<ControllerHarness onDatasetChanged={vi.fn()} onProfileInvalidated={vi.fn()} onDeliveryInvalidated={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Solo tipos" }));
    await waitFor(() => expect(screen.getByTestId("change-unchanged")).toHaveTextContent("true"));
  });

  it("aplica un plan que solo convierte columnas a número (RV18)", async () => {
    const apply = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({
      dataset, changedCellCount: 0, affectedRowCount: 0, removedRowCount: 0, renamedColumnCount: 0, renames: [], typedColumnCount: 1, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
    });
    const callbacks = {
      onDatasetChanged: vi.fn(), onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    fireEvent.click(screen.getByRole("button", { name: "Solo tipos" }));

    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Propuesta aplicada: 1 columna convertida a número."));
    expect(apply).toHaveBeenCalledWith(expect.objectContaining({ castColumns: ["Quantity"] }), expect.any(Function));
    expect(callbacks.onDatasetChanged).toHaveBeenCalledWith(dataset);
    expect(callbacks.onDeliveryInvalidated).toHaveBeenCalled();
  });

  it("maneja errores, refresco de historial fallido y dataset ausente sin ejecutar IPC", async () => {
    const removeRows = vi.spyOn(bridge, "removeEmptyRows").mockRejectedValue(new Error("fallo controlado"));
    vi.spyOn(bridge, "getHistoryState").mockRejectedValue(new Error("historial no disponible"));
    const callbacks = {
      onDatasetChanged: vi.fn(), onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} activeDataset={null} />);
    fireEvent.click(screen.getByRole("button", { name: "Filas vacías" }));
    expect(removeRows).not.toHaveBeenCalled();

    cleanup();
    render(<ControllerHarness {...callbacks} />);
    fireEvent.click(screen.getByRole("button", { name: "Filas vacías" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("error"));
    fireEvent.click(screen.getByRole("button", { name: "Limpiar estado" }));
    expect(screen.getByRole("status")).toHaveTextContent("idle");

    cleanup();
    vi.spyOn(bridge, "applySafeCorrections").mockRejectedValue(new Error("correcciones no disponibles"));
    vi.spyOn(bridge, "undoLastChange").mockRejectedValue(new Error("historial no disponible"));
    render(<ControllerHarness {...callbacks} />);
    fireEvent.click(screen.getByRole("button", { name: "Recomendadas" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("error"));
    fireEvent.click(screen.getByRole("button", { name: "Deshacer controlador" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("error"));
  });

  it("cubre impactos unitarios y las ramas singulares de las acciones", async () => {
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    vi.spyOn(bridge, "maskPersonalValues").mockResolvedValue({ dataset, changedCellCount: 1, changedColumnCount: 1 });
    vi.spyOn(bridge, "normalizeBooleanValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "activo", changedCellCount: 1 }] });
    vi.spyOn(bridge, "parseDateValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "fecha", changedCellCount: 1 }] });
    vi.spyOn(bridge, "fixEncodingValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "nombre", changedCellCount: 1 }] });
    vi.spyOn(bridge, "castNumericValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "total", changedCellCount: 1 }] });
    vi.spyOn(bridge, "nullifyInvalidTypeValues").mockResolvedValue({ dataset, affectedRowCount: 2, changedCellCount: 2, changedColumns: [{ name: "fecha", changedCellCount: 2 }] });
    vi.spyOn(bridge, "imputeMissingValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "estado", changedCellCount: 1 }] });
    vi.spyOn(bridge, "imputeOutlierValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "total", changedCellCount: 1 }] });
    vi.spyOn(bridge, "capOutlierValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 0, changedColumns: [] });
    vi.spyOn(bridge, "dropOutlierValues").mockResolvedValue({ dataset, affectedRowCount: 0, changedCellCount: 0, changedColumns: [] });
    vi.spyOn(bridge, "imputeCategoricalValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "estado", changedCellCount: 1 }] });
    vi.spyOn(bridge, "enableRowAudit").mockResolvedValue({ dataset, affectedRowCount: 0 });
    vi.spyOn(bridge, "normalizeColumnNames").mockResolvedValue({ dataset, renamedColumnCount: 1, renames: [{ from: " Nombre ", to: "nombre" }] });
    vi.spyOn(bridge, "trimTextValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "nombre", changedCellCount: 1 }] });
    vi.spyOn(bridge, "normalizeTextValues").mockResolvedValue({ dataset, affectedRowCount: 1, changedCellCount: 1, changedColumns: [{ name: "nombre", changedCellCount: 1 }] });
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue({ dataset, changedCellCount: 1, affectedRowCount: 1, removedRowCount: 0, renamedColumnCount: 0, renames: [], typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0 });
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} />);

    for (const [name, expected] of [
      ["Proteger personales", "1 valor en 1 columna"],
      ["Booleanos", "Se normalizó 1 valor booleano"],
      ["Fechas", "Se interpretó 1 valor de fecha"],
      ["Codificación", "1 celda"],
      ["Números", "Se convirtió 1 valor numérico"],
      ["Tipos incompatibles", "2 valores incompatibles"],
      ["Imputar", "Se imputó 1 valor nulo"],
      ["Outliers", "Se reemplazó 1 valor atípico"],
      ["Capear", "No se detectaron valores atípicos"],
      ["Eliminar atípicos", "No se detectaron filas atípicas"],
      ["Categorías", "Se completó 1 nulo textual"],
      ["Auditoría", "no produjo cambios"],
      ["Columnas", "Se normalizó 1 nombre"],
      ["Recortar", "1 celda en 1 fila"],
      ["Texto", "1 celda en 1 fila"],
      ["Recomendadas", "Propuesta aplicada: 1 celda actualizada"],
    ] as const) {
      fireEvent.click(screen.getByRole("button", { name }));
      await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(expected));
    }
    expect(callbacks.onDatasetChanged).toHaveBeenCalled();
  });

  it("restaura el estado de cancelación si el bridge rechaza la solicitud", async () => {
    let rejectRemoval!: (error: Error) => void;
    vi.spyOn(bridge, "removeDuplicates").mockReturnValue(new Promise((_, reject) => { rejectRemoval = reject; }));
    vi.spyOn(bridge, "cancelOperation").mockRejectedValue(new Error("cancelación no disponible"));
    render(<ControllerHarness
      onDatasetChanged={vi.fn()}
      onProfileInvalidated={vi.fn()}
      onDeliveryInvalidated={vi.fn()}
    />);
    fireEvent.click(screen.getByRole("button", { name: "Duplicar" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar preparación" }));
    await waitFor(() => expect(screen.getByTestId("cancel-requested")).toHaveTextContent("no"));
    rejectRemoval(new Error("fallo de operación"));
    await waitFor(() => expect(screen.getByTestId("change-status")).toHaveTextContent("error"));
  });

  it("ignora todas las mutaciones y cambios de historial sin dataset activo", () => {
    const callbacks = {
      onDatasetChanged: vi.fn(),
      onProfileInvalidated: vi.fn(),
      onDeliveryInvalidated: vi.fn(),
    };
    render(<ControllerHarness {...callbacks} activeDataset={null} />);

    for (const name of [
      "Duplicar",
      "Parecidos",
      "Filas vacías",
      "Constantes",
      "Vacías",
      "Alta nulidad",
      "Identificadores",
      "Personales",
      "Proteger personales",
      "Fechas",
      "Números",
      "Booleanos",
      "Codificación",
      "Tipos incompatibles",
      "Imputar",
      "Categorías",
      "Outliers",
      "Capear",
      "Eliminar atípicos",
      "Auditoría",
      "Columnas",
      "Recortar",
      "Texto",
      "Recomendadas",
      "Solo tipos",
      "Receta",
      "Deshacer controlador",
      "Rehacer controlador",
    ]) {
      fireEvent.click(screen.getByRole("button", { name }));
    }

    expect(callbacks.onDatasetChanged).not.toHaveBeenCalled();
    expect(callbacks.onProfileInvalidated).not.toHaveBeenCalled();
    expect(callbacks.onDeliveryInvalidated).not.toHaveBeenCalled();
  });

  it.each([
    ["Duplicar", "removeDuplicates"],
    ["Parecidos", "removeNearDuplicates"],
    ["Filas vacías", "removeEmptyRows"],
    ["Constantes", "removeConstantColumns"],
    ["Recomendadas", "applySafeCorrections"],
    ["Receta", "applyTransformRecipe"],
    ["Deshacer controlador", "undoLastChange"],
    ["Rehacer controlador", "redoLastChange"],
  ] as const)("si falla «%s», dice el error y no toca el dataset ni la entrega", async (button, command) => {
    vi.spyOn(bridge, command).mockRejectedValue(new Error("disco lleno"));
    const callbacks = { onDatasetChanged: vi.fn(), onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn() };
    render(<ControllerHarness {...callbacks} />);
    fireEvent.click(screen.getByRole("button", { name: button }));
    await waitFor(() => expect(screen.getByTestId("change-status")).toHaveTextContent("error"));
    for (const callback of Object.values(callbacks)) expect(callback).not.toHaveBeenCalled();
  });

  it("«Rellenar» de una columna dice cuántos nulos rellenó y dónde, o que no quedaba ninguno", async () => {
    const result = {
      dataset, changedCellCount: 0, renamedColumnCount: 0, removedRowCount: 0,
      typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 7,
    } as Awaited<ReturnType<typeof bridge.applySafeCorrections>>;
    const apply = vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue(result);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const { result: hook } = renderHook(() => usePrepareController({
      activeDataset: dataset, onDatasetChanged, onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn(),
    }));
    const onlyFill = {
      trimText: false, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false,
      imputeMissing: true, imputeColumns: ["nombre"],
    };
    await act(() => hook.current.applyRecommendedCorrections(onlyFill, NO_DECISIONS));
    expect(hook.current.changeStatus).toMatchObject({ kind: "applied", message: "Se rellenaron 7 nulos en nombre." });
    expect(onDatasetChanged).toHaveBeenCalledOnce();

    apply.mockResolvedValue({ ...result, imputedCellCount: 0 });
    await act(() => hook.current.applyRecommendedCorrections(onlyFill, NO_DECISIONS));
    expect(hook.current.changeStatus).toMatchObject({ message: "No quedaba ningún nulo que rellenar.", unchanged: true });
    expect(onDatasetChanged).toHaveBeenCalledOnce();
  });

  it("applies a plan that only adds the computed column", async () => {
    const result = {
      dataset, changedCellCount: 0, renamedColumnCount: 0, removedRowCount: 0,
      typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0,
      lineAmountColumn: "Importe",
    } as Awaited<ReturnType<typeof bridge.applySafeCorrections>>;
    vi.spyOn(bridge, "applySafeCorrections").mockResolvedValue(result);
    vi.spyOn(bridge, "getHistoryState").mockResolvedValue(history);
    const onDatasetChanged = vi.fn();
    const { result: hook } = renderHook(() => usePrepareController({
      activeDataset: dataset, onDatasetChanged, onProfileInvalidated: vi.fn(), onDeliveryInvalidated: vi.fn(),
    }));
    await act(() => hook.current.applyRecommendedCorrections({
      trimText: false, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false,
      lineAmount: { quantity: "Quantity", price: "UnitPrice", name: "Importe" },
    }, NO_DECISIONS));
    expect(hook.current.changeStatus).toMatchObject({ kind: "applied", changes: ["Columna «Importe» añadida"], unchanged: false });
    expect(onDatasetChanged).toHaveBeenCalledOnce();
  });
});
