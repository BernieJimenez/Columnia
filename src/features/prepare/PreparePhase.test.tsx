import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as bridge from "../../bridge";
import type { DatasetPreview, DatasetProfile, HistoryState, LoadedRecipe, SafeCorrectionOptions, SavedRecipe, SnapshotRevisionComparison, TransformRecipe } from "../../bridge";
import { PreparePhase } from "./PreparePhase";
import { TransformRecipeEditor } from "./TransformRecipeEditor";
import { EMPTY_HISTORY } from "./prepareModel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const dataset: DatasetPreview = {
  fileName: "clientes.csv",
  fileSizeBytes: 128,
  rowCount: 2,
  columnCount: 2,
  columns: [
    { name: "nombre", dataType: "String" },
    { name: "total", dataType: "Int64" },
  ],
  rows: [[" Ana ", "10"], ["Luis", "20"]],
};

const emptyRecipe: TransformRecipe = {
  renames: [], casts: [], dateParses: [], filters: [], calculatedColumn: null,
  findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
  outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
};

function openColumnCorrections() {
  fireEvent.click(screen.getByText("Corregir columna por columna"));
}

/** The rows of «Columnas con algo que corregir», across its groups, in order. */
function columnFixRows(): HTMLElement[] {
  const section = screen.getByRole("heading", { name: "Columnas con algo que corregir" }).closest("section")!;
  return Array.from(section.querySelectorAll<HTMLElement>("li.cleaning-signals__column"));
}

function rowName(row: HTMLElement): string {
  return row.querySelector(".cleaning-signals__column-name strong")?.textContent ?? "";
}

function openTextAndRows() {
  fireEvent.click(screen.getByText("Limpiar texto y filas"));
}

function toggleTransforms() {
  fireEvent.click(screen.getByText("Transformar columnas"));
}

const cleaningSignalsProfile: DatasetProfile = {
  rowCount: 5,
  duplicateRowCount: 1,
  nearDuplicateRowCount: 1,
  duplicatePercentage: 20,
  columns: [{
    name: "email",
    dataType: "String",
    nullCount: 1,
    completenessPercentage: 50,
    uniqueCount: 1,
    minimum: "ana@example.com",
    maximum: "ana@example.com",
    mean: null,
    emptyCount: 0,
    minimumLength: 15,
    maximumLength: 15,
    averageLength: 15,
    suggestedType: "boolean",
    typeMatchPercentage: 100,
    invalidTypeCount: 1,
    sentinelCount: 1,
    encodingIssueCount: 2,
    privacySignal: "email",
    standardDeviation: null,
    firstQuartile: null,
    median: null,
    thirdQuartile: null,
    outlierCount: null,
    histogram: null,
    dateOrder: null,
    dateHasTime: null,
    untrimmedCount: null,
  }, {
    name: "fecha_alta",
    dataType: "String",
    nullCount: 0,
    completenessPercentage: 100,
    uniqueCount: 5,
    minimum: "2025-01-01",
    maximum: "2025-01-05",
    mean: null,
    emptyCount: 0,
    minimumLength: 10,
    maximumLength: 10,
    averageLength: 10,
    suggestedType: "date",
    typeMatchPercentage: 100,
    invalidTypeCount: 0,
    sentinelCount: 0,
    encodingIssueCount: 0,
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
  }, {
    name: "cantidad",
    dataType: "String",
    nullCount: 0,
    completenessPercentage: 100,
    uniqueCount: 5,
    minimum: "1",
    maximum: "5",
    mean: null,
    emptyCount: 0,
    minimumLength: 1,
    maximumLength: 1,
    averageLength: 1,
    suggestedType: "integer",
    typeMatchPercentage: 100,
    invalidTypeCount: 0,
    sentinelCount: 0,
    encodingIssueCount: 0,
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
  }, {
    name: "empty_column",
    dataType: "String",
    nullCount: 5,
    completenessPercentage: 0,
    uniqueCount: 0,
    minimum: null,
    maximum: null,
    mean: null,
    emptyCount: 0,
    minimumLength: null,
    maximumLength: null,
    averageLength: null,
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
  }, {
    name: "high_null",
    dataType: "String",
    nullCount: 4,
    completenessPercentage: 20,
    uniqueCount: 1,
    minimum: "ok",
    maximum: "ok",
    mean: null,
    emptyCount: 0,
    minimumLength: 2,
    maximumLength: 2,
    averageLength: 2,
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
  }, {
    name: "customer_id",
    dataType: "String",
    nullCount: 0,
    completenessPercentage: 100,
    uniqueCount: 5,
    minimum: null,
    maximum: null,
    mean: null,
    emptyCount: 0,
    minimumLength: 1,
    maximumLength: 2,
    averageLength: 1.5,
    suggestedType: null,
    typeMatchPercentage: null,
    invalidTypeCount: null,
    sentinelCount: 0,
    encodingIssueCount: 0,
    privacySignal: "identifier",
    standardDeviation: null,
    firstQuartile: null,
    median: null,
    thirdQuartile: null,
    outlierCount: null,
    histogram: null,
    dateOrder: null,
    dateHasTime: null,
    untrimmedCount: null,
  }, {
    name: "amount",
    dataType: "Int64",
    nullCount: 0,
    completenessPercentage: 100,
    uniqueCount: 5,
    minimum: "1",
    maximum: "100",
    mean: 22,
    emptyCount: 0,
    minimumLength: null,
    maximumLength: null,
    averageLength: null,
    suggestedType: null,
    typeMatchPercentage: null,
    invalidTypeCount: null,
    sentinelCount: null,
    encodingIssueCount: null,
    privacySignal: null,
    standardDeviation: 40,
    firstQuartile: 2,
    median: 3,
    thirdQuartile: 4,
    outlierCount: 1,
    histogram: null,
    dateOrder: null,
    dateHasTime: null,
    untrimmedCount: null,
  }, {
    // FUN-71: constant means the same value in every row, no empty cell.
    name: "estado",
    dataType: "String",
    nullCount: 0,
    completenessPercentage: 100,
    uniqueCount: 1,
    minimum: "activo",
    maximum: "activo",
    mean: null,
    emptyCount: 0,
    minimumLength: 6,
    maximumLength: 6,
    averageLength: 6,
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
  }],
};

describe("PreparePhase", () => {
  it("mantiene el comparador plegado hasta pedirlo y permite ejecutarlo con foco en su resumen", async () => {
    const history: HistoryState = {
      ...EMPTY_HISTORY,
      snapshotsEnabled: true,
      canUndo: true,
      currentIndex: 1,
      entryCount: 2,
      entries: [
        { id: "revision-before-0001", index: 0, label: "Dataset cargado", isCurrent: false },
        { id: "revision-after-0002", index: 1, label: "Cambios aplicados", isCurrent: true },
      ],
    };
    const comparison: SnapshotRevisionComparison = {
      beforeSnapshotId: "revision-before-0001",
      afterSnapshotId: "revision-after-0002",
      beforeLabel: "Dataset cargado",
      afterLabel: "Cambios aplicados",
      before: { rowCount: 2, columnCount: 2, nullCount: 0, invalidTypeCount: 0, duplicateRowCount: 0 },
      after: { rowCount: 2, columnCount: 2, nullCount: 0, invalidTypeCount: 0, duplicateRowCount: 0 },
      deltas: { rowCount: 0, columnCount: 0, nullCount: 0, invalidTypeCount: 0, duplicateRowCount: 0 },
      columns: [],
      quality: {
        configuredRuleCount: 0,
        comparableRuleCount: 0,
        nonComparableRuleCount: 0,
        improvedRuleCount: 0,
        degradedRuleCount: 0,
        beforePassedRuleCount: 0,
        afterPassedRuleCount: 0,
        rules: [],
      },
    };
    const compare = vi.spyOn(bridge, "compareHistorySnapshots").mockResolvedValue(comparison);
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "idle" }}
      historyStatus={history}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    const summary = screen.getByText("Medir el efecto de los cambios").closest("summary");
    expect(summary).not.toBeNull();
    const disclosure = summary?.closest("details");
    expect(disclosure).not.toHaveAttribute("open");
    expect(screen.getByRole("complementary", { name: "Historial de cambios" })).toBeVisible();
    // AUD-053: a single history landmark; the inner block carries no name of its own.
    expect(screen.queryAllByRole("region", { name: /historial/i })).toHaveLength(0);
    expect(screen.getAllByLabelText("Historial de cambios")).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Deshacer" })).toBeEnabled();
    const beforeSelector = screen.getByLabelText("Antes");
    const compareButton = screen.getByRole("button", { name: "Comparar agregados" });
    expect(beforeSelector).not.toBeVisible();
    expect(compareButton).not.toBeVisible();

    summary?.focus();
    expect(summary).toHaveFocus();
    fireEvent.click(summary!);
    expect(disclosure).toHaveAttribute("open");
    expect(summary).toHaveFocus();
    expect(beforeSelector).toBeVisible();
    expect(compareButton).toBeVisible();
    expect(beforeSelector).toHaveValue("revision-before-0001");
    expect(screen.getByRole("combobox", { name: "Después" })).toHaveValue("revision-after-0002");

    fireEvent.click(compareButton);
    expect(compare).toHaveBeenCalledWith(
      "revision-before-0001",
      "revision-after-0002",
      [],
      expect.any(Function),
    );
    expect(await screen.findByLabelText("Resultado agregado de revisiones")).toBeInTheDocument();
  });

  it("conserva tabs ARIA y selección explícita para normalizar texto", () => {
    const onNormalizeText = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
    onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={onNormalizeText}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    const normalize = screen.getByRole("button", { name: "Normalizar texto seleccionado" });
    // Blocked but focusable, with the reason read with it.
    expect(normalize).toHaveAttribute("aria-disabled", "true");
    expect(normalize).toHaveAccessibleDescription("Elige al menos una columna para normalizar.");
    fireEvent.click(normalize);
    expect(onNormalizeText).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("checkbox", { name: "nombre" }));
    expect(normalize).not.toHaveAttribute("aria-disabled");
    expect(normalize).toHaveAccessibleName("Normalizar 1 columna");
    fireEvent.click(normalize);
    expect(onNormalizeText).toHaveBeenCalledWith(["nombre"], true);

    expect(screen.queryByRole("tab")).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Cambiar columnas y tipos" })).not.toBeInTheDocument();
    toggleTransforms();
    expect(screen.getByRole("heading", { name: "Cambiar columnas y tipos" })).toBeInTheDocument();
  });

  it("respeta disponibilidad y callbacks de Deshacer/Rehacer", () => {
    const onUndo = vi.fn();
    const onRedo = vi.fn();
    const history: HistoryState = {
      ...EMPTY_HISTORY,
      canUndo: true,
      entryCount: 1,
      entries: [{ id: "history-test-0", index: 0, label: "Normalizar texto", isCurrent: true }],
    };
    render(<PreparePhase
      dataset={dataset} profileStatus={{ kind: "idle" }} changeStatus={{ kind: "idle" }}
      historyStatus={history}  onCancelProfile={() => undefined}
      recipeDraft={null} recipeSession={0}
      onRemoveConstantColumns={() => undefined} onRemoveEmptyColumns={() => undefined} onRemoveHighNullColumns={() => undefined} onNormalizeBooleans={() => undefined} onImputeMissingValues={() => undefined} onEnableRowAudit={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined} onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={onUndo} onRedo={onRedo}
    />);

    fireEvent.click(screen.getByRole("button", { name: "Deshacer" }));
    expect(onUndo).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Rehacer" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/Versión actual: Normalizar texto/)).toBeInTheDocument();
  });

  it("muestra el resultado con Deshacer junto a las herramientas y se puede cerrar (AUD-057)", () => {
    const onUndo = vi.fn();
    const history: HistoryState = {
      ...EMPTY_HISTORY,
      canUndo: true,
      entryCount: 1,
      entries: [{ id: "history-test-0", index: 0, label: "Filas vacías", isCurrent: true }],
    };
    render(<PreparePhase
      dataset={dataset} profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "applied", message: "Se eliminó 1 fila vacía." }}
      historyStatus={history} onCancelProfile={() => undefined}
      recipeDraft={null} recipeSession={0}
      onRemoveConstantColumns={() => undefined} onRemoveEmptyColumns={() => undefined} onRemoveHighNullColumns={() => undefined} onNormalizeBooleans={() => undefined} onImputeMissingValues={() => undefined} onEnableRowAudit={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined} onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={onUndo} onRedo={() => undefined}
    />);

    const line = screen.getByLabelText("Resultado del último cambio");
    expect(within(line).getByText("Se eliminó 1 fila vacía.")).toBeInTheDocument();
    fireEvent.click(within(line).getByRole("button", { name: "Deshacer este cambio" }));
    expect(onUndo).toHaveBeenCalledOnce();
    fireEvent.click(within(line).getByRole("button", { name: "Cerrar" }));
    expect(screen.queryByLabelText("Resultado del último cambio")).not.toBeInTheDocument();
    // The history panel keeps the one announcement, with the message not shown twice.
    expect(screen.getByText("Se eliminó 1 fila vacía.").closest('[role="status"]')).not.toBeNull();
  });

  it("presenta una fila por columna con algo que corregir y una sola acción recomendada en cada una", async () => {
    const onRemoveConstantColumns = vi.fn();
    const onRemoveEmptyColumns = vi.fn();
    const onRemoveHighNullColumns = vi.fn();
    const onNormalizeBooleans = vi.fn();
    const onParseDates = vi.fn();
    const onCastNumeric = vi.fn();
    const onFixEncoding = vi.fn();
    const onImputeOutliers = vi.fn();
    const onCapOutliers = vi.fn();
    const onDropOutliers = vi.fn();
    const onEnableRowAudit = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={onRemoveConstantColumns}
      onRemoveEmptyColumns={onRemoveEmptyColumns}
      onRemoveHighNullColumns={onRemoveHighNullColumns}
      onNormalizeBooleans={onNormalizeBooleans}
      onParseDates={onParseDates}
      onCastNumeric={onCastNumeric}
      onFixEncoding={onFixEncoding}
      onNullifyInvalidTypes={vi.fn()}
      onMaskPersonalValues={vi.fn()}
      onRemovePersonalColumns={vi.fn()}
      onRemoveIdentifierColumns={vi.fn()}
      onRemoveNearDuplicates={vi.fn()}
      onImputeMissingValues={vi.fn()}
      onImputeCategoricalValues={vi.fn()}
      onImputeOutliers={onImputeOutliers}
      onCapOutliers={onCapOutliers}
      onDropOutliers={onDropOutliers}
      onEnableRowAudit={onEnableRowAudit}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    // «Ver incompatibles», among what the person decides, opens the section on the first such column.
    fireEvent.click(screen.getByRole("button", { name: "Ver incompatibles" }));
    expect(document.getElementById("prepare-quality-incompatibleTypes")).toHaveFocus();
    expect(document.getElementById("prepare-quality-incompatibleTypes")).toHaveAccessibleName("email");
    expect(screen.getByText("Corregir columna por columna").closest("details")).toHaveAttribute("open");

    // One row per column with something to fix, most serious first: removals,
    // then types, outliers and, last, the key; none for «nombre» or «total».
    const rows = columnFixRows();
    expect(rows.map(rowName)).toEqual([
      "empty_column", "high_null", "estado", "email", "cantidad", "fecha_alta", "amount", "customer_id",
    ]);
    // Short subtitles group the rows, in the same order.
    const section = screen.getByRole("heading", { name: "Columnas con algo que corregir" }).closest("section")!;
    expect(within(section).getAllByRole("heading", { level: 5 }).map((heading) => heading.textContent)).toEqual([
      "Columnas sin datos útiles", "Tipos que no cuadran", "Valores atípicos", "Identificadores",
    ]);
    expect(within(section).getByRole("list", { name: "Columnas sin datos útiles" })).toBeInTheDocument();
    const row = (name: string) => rows.find((item) => rowName(item) === name)!;
    // The row is named by its column, and its content is still there to read.
    expect(row("email")).toHaveAccessibleName("email");
    expect(row("email")).not.toHaveAttribute("aria-label");
    // What happens, figures of every row, in one sentence.
    expect(row("email")).toHaveTextContent(
      "20 % nulos (1 fila) · 1 marcador «sin dato» · 1 valor incompatible con sí/no · posible correo electrónico · 2 valores con acentos mal leídos («Ã¡» en lugar de «á») · sí/no escrito de varias formas",
    );
    expect(row("high_null")).toHaveTextContent("80 % nulos (4 filas)");
    // The craft's words first; the rule's name only as a secondary explanation.
    expect(row("amount")).toHaveTextContent("1 valor fuera del rango normal, lejos de la mitad central de sus datos (regla IQR)");
    expect(row("amount")).toHaveTextContent("Número");

    // At most one visible recommendation per row: the other options are folded.
    for (const item of rows) {
      const visible = within(item).queryAllByRole("button").filter((button) => !button.closest(".cleaning-signals__more"));
      expect(visible).toHaveLength(rowName(item) === "customer_id" ? 0 : 1);
    }
    // A key is never recommended for removal: a note, and removing it only under «Otras opciones».
    expect(row("customer_id")).toHaveTextContent("Parece un identificador: suele ser la clave de la tabla.");
    const keyOptions = within(row("customer_id")).getByText("Otras opciones").closest("details")!;
    expect(within(keyOptions).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Eliminar columna identificadora «customer_id»…",
    ]);
    expect(within(row("email")).getAllByRole("button")[0]).toHaveTextContent("Dejar como nulos 1 valor incompatible de «email»…");
    const emailOptions = within(row("email")).getByText("Otras opciones").closest("details")!;
    expect(within(emailOptions).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Ocultar los valores de «email»…",
      "Eliminar columna «email»…",
      "Corregir acentos en 2 valores de «email»",
      "Unificar sí/no en «email»",
    ]);

    fireEvent.click(within(row("estado")).getByRole("button", { name: "Eliminar columna «estado»" }));
    expect(onRemoveConstantColumns).toHaveBeenCalledOnce();
    fireEvent.click(within(row("empty_column")).getByRole("button", { name: "Eliminar columna «empty_column»" }));
    expect(onRemoveEmptyColumns).toHaveBeenCalledOnce();
    fireEvent.click(within(row("high_null")).getByRole("button", { name: "Eliminar columna «high_null»" }));
    expect(onRemoveHighNullColumns).toHaveBeenCalledOnce();
    fireEvent.click(within(emailOptions).getByRole("button", { name: "Corregir acentos en 2 valores de «email»" }));
    expect(onFixEncoding).toHaveBeenCalledOnce();
    fireEvent.click(within(emailOptions).getByRole("button", { name: "Unificar sí/no en «email»" }));
    expect(onNormalizeBooleans).toHaveBeenCalledOnce();
    fireEvent.click(within(row("fecha_alta")).getByRole("button", { name: "Convertir «fecha_alta» a fecha" }));
    expect(onParseDates).toHaveBeenCalledOnce();
    fireEvent.click(within(row("cantidad")).getByRole("button", { name: "Convertir «cantidad» a número" }));
    expect(onCastNumeric).toHaveBeenCalledOnce();

    // The proposal and the summary of nulls never contradict each other.
    expect(document.getElementById("prepare-quality-missingValues")).toHaveTextContent(
      "Nulos: 10 nulos en 3 columnas y 1 marcador «sin dato» en 1 columna. La propuesta de arriba no rellena ninguno",
    );
    // The duplicate count waits for the simulation of the chain (FUN-12).
    expect(await screen.findByRole("checkbox", { name: "Quitar 1 fila duplicada" })).toBeChecked();
    // Rows that look alike are a change on several columns.
    const shared = screen.getByRole("heading", { name: "En varias columnas" }).closest("section")!;
    expect(within(shared).getByRole("button", { name: "Eliminar 1 fila parecida…" }).closest("details")).toHaveClass("prepare-tool--signals");
    expect(shared).toHaveTextContent("1 fila coincide con otra al ignorar mayúsculas, espacios y acentos.");
    expect(shared).not.toHaveTextContent("revisión manual");

    // UX-14: the three outlier actions ask first and «Cancelar» changes nothing.
    const recommendedOutlier = within(row("amount")).getByRole("button", { name: "Limitar 1 valor atípico de «amount» al rango normal…" });
    fireEvent.click(recommendedOutlier);
    expect(screen.getByRole("alertdialog")).toHaveTextContent("lejos de la mitad central de sus datos: más de 1,5 veces el ancho de esa mitad");
    expect(screen.getByRole("alertdialog")).toHaveTextContent("(regla IQR, del rango intercuartílico)");
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Cancelar" }));
    expect(onCapOutliers).not.toHaveBeenCalled();
    fireEvent.click(recommendedOutlier);
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Limitar valores atípicos" }));
    expect(onCapOutliers).toHaveBeenCalledOnce();
    fireEvent.click(within(row("amount")).getByRole("button", { name: "Reemplazar 1 valor atípico de «amount» por la mediana…" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Se reemplazará por la mediana de su columna el valor atípico de amount.");
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Reemplazar valores atípicos por la mediana" }));
    expect(onImputeOutliers).toHaveBeenCalledOnce();
    fireEvent.click(within(row("amount")).getByRole("button", { name: "Eliminar hasta 1 fila con valores atípicos de «amount»…" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("Se eliminará la fila que contiene el valor atípico de amount.");
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Eliminar filas atípicas" }));
    expect(onDropOutliers).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Activar trazabilidad" }));
    expect(onEnableRowAudit).toHaveBeenCalledOnce();
    // The craft's words, not the engine's.
    expect(document.body).not.toHaveTextContent("UTF-8");
    expect(document.body).not.toHaveTextContent("correcciones recomendadas");
  });

  it("una columna con fechas ambiguas no ofrece «Convertir a fecha»: remite a la pregunta de la propuesta", () => {
    const fecha = cleaningSignalsProfile.columns[1]!;
    const profile: DatasetProfile = {
      ...cleaningSignalsProfile, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0,
      columns: [{ ...fecha, name: "pago", dateOrder: "ambiguous" }],
    };
    const onParseDates = vi.fn();
    render(<PreparePhase
      dataset={{ ...dataset, columns: [{ name: "pago", dataType: "String" }], columnCount: 1, rows: [["01/02/2024"]] }}
      profileStatus={{ kind: "ready", profile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onParseDates={onParseDates}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    openColumnCorrections();
    const [pago] = columnFixRows();
    expect(rowName(pago!)).toBe("pago");
    expect(pago).toHaveTextContent("texto con fechas");
    expect(pago).toHaveTextContent("Sus fechas se leen de dos formas (día/mes o mes/día): elige el orden en la propuesta de arriba.");
    expect(within(pago!).queryAllByRole("button")).toHaveLength(0);
    expect(screen.queryByRole("button", { name: /^Convertir .* a fecha/ })).not.toBeInTheDocument();
    // The question it points to is there, in the proposal.
    expect(screen.getByRole("group", { name: "¿Cómo se lee «01/02/2024»?" })).toBeInTheDocument();
  });

  it("mientras se aplica la propuesta, su botón dice el progreso y conserva su aspecto", () => {
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "working", action: "safe", progress: { operation: "prepare", stage: "Recortando", percent: 39.6 } }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    const primary = document.querySelector<HTMLElement>(".prepare-proposal__primary")!;
    expect(primary).toHaveTextContent("Aplicando la propuesta… 40 %");
    expect(primary).toHaveAttribute("aria-busy", "true");
    expect(primary).toHaveAttribute("aria-disabled", "true");
  });

  it("nunca ofrece eliminar y rellenar la misma columna, y «Desconocido» pide confirmación sin tocar las columnas a retirar", () => {
    const base = cleaningSignalsProfile.columns[4]!;
    const text = (name: string, nullCount: number, extra: Partial<typeof base> = {}) => ({
      ...base, name, dataType: "String", nullCount, completenessPercentage: 100 - nullCount,
      uniqueCount: 40, averageLength: 30, sentinelCount: 0, ...extra,
    });
    const profile: DatasetProfile = {
      ...cleaningSignalsProfile, rowCount: 100, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0,
      columns: [
        text("observaciones", 85),
        text("vacia", 100, { uniqueCount: 0 }),
        text("comentario", 30),
        text("notas", 10),
      ],
    };
    const onImputeCategoricalValues = vi.fn();
    const onApplyRecommended = vi.fn();
    render(<PreparePhase
      dataset={{ ...dataset, columns: profile.columns.map((column) => ({ name: column.name, dataType: "String" })), columnCount: 4, rows: [] }}
      profileStatus={{ kind: "ready", profile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onImputeCategoricalValues={onImputeCategoricalValues}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={onApplyRecommended}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    openColumnCorrections();
    const row = (name: string) => columnFixRows().find((item) => rowName(item) === name)!;
    // The removals come first.
    expect(columnFixRows().map(rowName)).toEqual(["vacia", "observaciones", "comentario", "notas"]);
    // Above the removal threshold: «Eliminar», nothing to fill, not even folded.
    for (const name of ["observaciones", "vacia"]) {
      expect(within(row(name)).getAllByRole("button").map((button) => button.textContent)).toEqual([`Eliminar columna «${name}»`]);
      expect(row(name)).not.toHaveTextContent(/Rellenar|Desconocido/);
    }
    // «Desconocido» touches two columns at once: it lives in «En varias columnas».
    expect(row("comentario")).toHaveTextContent("Se corrige más abajo, en «En varias columnas», junto con notas.");
    const shared = screen.getByRole("heading", { name: "En varias columnas" }).closest("section")!;
    fireEvent.click(within(shared).getByRole("button", { name: "Completar 40 nulos en 2 columnas como «Desconocido»…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Completar nulos como «Desconocido»" });
    expect(dialog).toHaveTextContent("Se escribirá «Desconocido» en 40 nulos de 2 columnas de texto: comentario (30) y notas (10).");
    expect(dialog).not.toHaveTextContent("observaciones");
    expect(dialog).not.toHaveTextContent("vacia");
    expect(onImputeCategoricalValues).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(onImputeCategoricalValues).not.toHaveBeenCalled();
    fireEvent.click(within(shared).getByRole("button", { name: "Completar 40 nulos en 2 columnas como «Desconocido»…" }));
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Completar 40 nulos" }));
    expect(onImputeCategoricalValues).toHaveBeenCalledOnce();
    expect(onApplyRecommended).not.toHaveBeenCalled();
  });

  it("rellena una columna sola tras confirmar, y la cifra de nulos es la de la propuesta", async () => {
    const base = cleaningSignalsProfile.columns[4]!;
    const profile: DatasetProfile = {
      ...cleaningSignalsProfile, rowCount: 100, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0,
      columns: [
        { ...base, name: "ciudad", dataType: "String", nullCount: 3, sentinelCount: 1, uniqueCount: 3, averageLength: 6 },
        { ...cleaningSignalsProfile.columns[6]!, name: "importe", nullCount: 20, outlierCount: 0, median: 40 },
      ],
    };
    const onApplyRecommended = vi.fn<(options: SafeCorrectionOptions) => void>();
    render(<PreparePhase
      dataset={{ ...dataset, columns: [{ name: "ciudad", dataType: "String" }, { name: "importe", dataType: "Int64" }], rows: [] }}
      profileStatus={{ kind: "ready", profile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onImputeCategoricalValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={onApplyRecommended}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    // The proposal fills the 3 nulls and the marker it converts first: 4.
    const proposalFill = await screen.findByRole("checkbox", { name: "Rellenar 4 nulos en 1 columna" });
    expect(proposalFill).not.toBeChecked();
    const summary = document.getElementById("prepare-quality-missingValues")!;
    expect(summary).toHaveTextContent("Nulos: 23 nulos en 2 columnas y 1 marcador «sin dato» en 1 columna.");
    expect(summary).toHaveTextContent("La propuesta de arriba rellena 4 de ellos en ciudad, contando los marcadores que antes convierte en nulos.");

    openColumnCorrections();
    const importe = columnFixRows().find((item) => rowName(item) === "importe")!;
    expect(importe).toHaveTextContent("20 % nulos (20 filas)");
    fireEvent.click(within(importe).getByRole("button", { name: "Rellenar 20 nulos de «importe» con la mediana (40)…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Rellenar nulos de importe" });
    expect(dialog).toHaveTextContent("Se escribirá la mediana de la columna (40) en 20 nulos de importe.");
    expect(onApplyRecommended).not.toHaveBeenCalled();
    // Filling can be undone: a normal primary, not a danger action.
    expect(within(dialog).getByRole("button", { name: "Rellenar 20 nulos" })).toHaveClass("primary-action");
    expect(within(dialog).getByRole("button", { name: "Rellenar 20 nulos" })).not.toHaveClass("danger-action");
    fireEvent.click(within(dialog).getByRole("button", { name: "Rellenar 20 nulos" }));
    expect(onApplyRecommended).toHaveBeenCalledWith({
      trimText: false,
      normalizeSentinels: false,
      normalizeColumnNames: false,
      removeDuplicates: false,
      imputeMissing: true,
      imputeColumns: ["importe"],
    }, { cleaning: { accepted: [{ change: "impute", columns: ["importe"] }], declined: [], dateOrders: [], normalizeColumnNames: false } });
  });

  it("tras rehacer hay un solo «Deshacer» en la zona de trabajo", () => {
    const history: HistoryState = {
      ...EMPTY_HISTORY,
      canUndo: true,
      currentIndex: 1,
      entryCount: 2,
      entries: [
        { id: "v0", index: 0, label: "Dataset cargado", isCurrent: false },
        { id: "v1", index: 1, label: "Recortar espacios", isCurrent: true },
      ],
    };
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "applied", message: "Se rehízo «Recortar espacios».", origin: "redo" }}
      historyStatus={history}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    const main = document.querySelector<HTMLElement>(".prepare-layout__main")!;
    expect(within(main).getAllByRole("button", { name: /^Deshacer/ })).toHaveLength(1);
    expect(within(main).getByRole("button", { name: "Deshacer este cambio" })).toBeInTheDocument();
    expect(within(main).queryByRole("button", { name: "Deshacer último cambio" })).not.toBeInTheDocument();
  });

  it("pide confirmar «Convertir números detectados» cuando quedarían celdas nulas", () => {
    const onCastNumeric = vi.fn();
    const profile: DatasetProfile = {
      ...cleaningSignalsProfile,
      columns: cleaningSignalsProfile.columns.map((column) => column.name === "cantidad"
        ? { ...column, typeMatchPercentage: 95, invalidTypeCount: 2 }
        : column),
    };
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onCastNumeric={onCastNumeric}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Convertir «cantidad» a número…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Convertir números detectados" });
    expect(dialog).toHaveTextContent("2 celdas que no son números quedarán nulas: cantidad (2)");
    expect(onCastNumeric).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(onCastNumeric).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Convertir «cantidad» a número…" }));
    fireEvent.click(screen.getByRole("button", { name: "Convertir y dejar nulas" }));
    expect(onCastNumeric).toHaveBeenCalledOnce();
  });

  it("solo promete deshacer cuando el historial está activo y no dice que la imputación no inventa (TXT-01)", () => {
    const base = {
      dataset,
      profileStatus: { kind: "ready" as const, profile: cleaningSignalsProfile },
      changeStatus: { kind: "idle" as const },
      recipeDraft: null,
      recipeSession: 0,
      onCancelProfile: () => undefined,
      onRemoveEmptyRows: () => undefined,
      onRemoveConstantColumns: () => undefined,
      onRemoveEmptyColumns: () => undefined,
      onRemoveHighNullColumns: () => undefined,
      onNormalizeBooleans: () => undefined,
      onImputeMissingValues: () => undefined,
      onEnableRowAudit: () => undefined,
      onApplyRecommended: () => undefined,
      onNormalizeText: () => undefined,
      onApplyTransforms: () => undefined,
      onRecipeDraftChange: () => undefined,
      onUndo: () => undefined,
      onRedo: () => undefined,
    };
    const view = render(<PreparePhase {...base} historyStatus={{ ...EMPTY_HISTORY, snapshotsEnabled: true }} />);
    expect(document.body).toHaveTextContent("Podrás deshacer el cambio desde el historial.");
    expect(document.body).not.toHaveTextContent("nunca inventa");
    expect(document.body).toHaveTextContent("inventa valores");
    view.rerender(<PreparePhase {...base} historyStatus={{ ...EMPTY_HISTORY, snapshotsEnabled: false }} />);
    expect(document.body).not.toHaveTextContent("Podrás deshacer el cambio desde el historial.");
    expect(document.body).toHaveTextContent("este cambio no se podrá deshacer");
  });

  it("confirma el impacto de duplicados parecidos sin exponer valores y permite cancelar", () => {
    const onRemoveNearDuplicates = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveNearDuplicates={onRemoveNearDuplicates}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 fila parecida…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Eliminar duplicados parecidos" });
    expect(dialog).toHaveTextContent("1 fila que coincide");
    expect(dialog).not.toHaveTextContent("Ana");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onRemoveNearDuplicates).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 fila parecida…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar duplicados parecidos" }));
    expect(onRemoveNearDuplicates).toHaveBeenCalledOnce();
  });

  it("confirma el retiro de identificadores sin exponer celdas y permite cancelarlo", () => {
    const onRemoveIdentifierColumns = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveNearDuplicates={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onRemoveIdentifierColumns={onRemoveIdentifierColumns}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna identificadora «customer_id»…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Eliminar columnas identificadoras" });
    expect(dialog).toHaveTextContent("1 columna identificadora");
    expect(dialog).toHaveTextContent("customer_id");
    expect(dialog).not.toHaveTextContent("Ana");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onRemoveIdentifierColumns).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna identificadora «customer_id»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 columna" }));
    expect(onRemoveIdentifierColumns).toHaveBeenCalledOnce();
  });

  it("confirma el retiro de PII por categorías agregadas sin exponer nombres ni valores", () => {
    const onRemovePersonalColumns = vi.fn();
    const onMaskPersonalValues = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveNearDuplicates={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onRemoveIdentifierColumns={() => undefined}
      onRemovePersonalColumns={onRemovePersonalColumns}
      onMaskPersonalValues={onMaskPersonalValues}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna «email»…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Eliminar columnas con datos personales" });
    expect(dialog).toHaveTextContent("1 columna personal");
    expect(dialog).toHaveTextContent("correo electrónico (1)");
    expect(dialog).not.toHaveTextContent("email");
    expect(dialog).not.toHaveTextContent("ana@example.com");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onRemovePersonalColumns).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna «email»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 columna" }));
    expect(onRemovePersonalColumns).toHaveBeenCalledOnce();

    fireEvent.click(screen.getByRole("button", { name: "Ocultar los valores de «email»…" }));
    const maskDialog = screen.getByRole("alertdialog", { name: "Ocultar datos personales detectados" });
    expect(maskDialog).toHaveTextContent("1 columna personal");
    expect(maskDialog).toHaveTextContent("[REDACTED]");
    expect(maskDialog).not.toHaveTextContent("email");
    expect(maskDialog).not.toHaveTextContent("ana@example.com");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onMaskPersonalValues).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Ocultar los valores de «email»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Ocultar valores personales" }));
    expect(onMaskPersonalValues).toHaveBeenCalledOnce();
  });

  it("confirma apartar valores incompatibles sin exponer celdas", () => {
    const onNullifyInvalidTypes = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveNearDuplicates={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onRemoveIdentifierColumns={() => undefined}
      onRemovePersonalColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onFixEncoding={() => undefined}
      onNullifyInvalidTypes={onNullifyInvalidTypes}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Dejar como nulos 1 valor incompatible de «email»…" }));
    const dialog = screen.getByRole("alertdialog", { name: "Dejar como nulos los valores incompatibles" });
    expect(dialog).toHaveTextContent("1 columna");
    expect(dialog).not.toHaveTextContent("Ana");
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onNullifyInvalidTypes).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Dejar como nulos 1 valor incompatible de «email»…" }));
    // The button and the dialog use the same verb.
    fireEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Dejar como nulos 1 valor" }));
    expect(onNullifyInvalidTypes).toHaveBeenCalledOnce();
  });

  it("ejecuta callbacks opcionales y cierra confirmaciones con Escape", () => {
    const onRemoveNearDuplicates = vi.fn();
    const onRemoveIdentifierColumns = vi.fn();
    const onRemovePersonalColumns = vi.fn();
    const onMaskPersonalValues = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveNearDuplicates={onRemoveNearDuplicates}
      onRemoveIdentifierColumns={onRemoveIdentifierColumns}
      onRemovePersonalColumns={onRemovePersonalColumns}
      onMaskPersonalValues={onMaskPersonalValues}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    openColumnCorrections();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 fila parecida…" }));
    fireEvent.keyDown(screen.getByRole("alertdialog", { name: "Eliminar duplicados parecidos" }), { key: "Escape" });
    expect(screen.queryByRole("alertdialog", { name: "Eliminar duplicados parecidos" })).not.toBeInTheDocument();
    expect(onRemoveNearDuplicates).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 fila parecida…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar duplicados parecidos" }));
    expect(onRemoveNearDuplicates).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog", { name: "Eliminar duplicados parecidos" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna identificadora «customer_id»…" }));
    fireEvent.keyDown(screen.getByRole("alertdialog", { name: "Eliminar columnas identificadoras" }), { key: "Escape" });
    expect(screen.queryByRole("alertdialog", { name: "Eliminar columnas identificadoras" })).not.toBeInTheDocument();
    expect(onRemoveIdentifierColumns).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna identificadora «customer_id»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 columna" }));
    expect(onRemoveIdentifierColumns).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog", { name: "Eliminar columnas identificadoras" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna «email»…" }));
    fireEvent.keyDown(screen.getByRole("alertdialog", { name: "Eliminar columnas con datos personales" }), { key: "Escape" });
    expect(screen.queryByRole("alertdialog", { name: "Eliminar columnas con datos personales" })).not.toBeInTheDocument();
    expect(onRemovePersonalColumns).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar columna «email»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Eliminar 1 columna" }));
    expect(onRemovePersonalColumns).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog", { name: "Eliminar columnas con datos personales" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Ocultar los valores de «email»…" }));
    fireEvent.keyDown(screen.getByRole("alertdialog", { name: "Ocultar datos personales detectados" }), { key: "Escape" });
    expect(screen.queryByRole("alertdialog", { name: "Ocultar datos personales detectados" })).not.toBeInTheDocument();
    expect(onMaskPersonalValues).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Ocultar los valores de «email»…" }));
    fireEvent.click(screen.getByRole("button", { name: "Ocultar valores personales" }));
    expect(onMaskPersonalValues).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog", { name: "Ocultar datos personales detectados" })).not.toBeInTheDocument();
  });

  it("cubre estados de análisis, plegables de Más cambios y limpieza de texto seleccionada", () => {
    const callbacks = {
      onCancelProfile: vi.fn(),
      onCancelPrepare: vi.fn(),
      onRemoveNearDuplicates: vi.fn(),
      onRemoveEmptyRows: vi.fn(),
      onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(),
      onRemoveHighNullColumns: vi.fn(),
      onRemoveIdentifierColumns: vi.fn(),
      onRemovePersonalColumns: vi.fn(),
      onNormalizeBooleans: vi.fn(),
      onFixEncoding: vi.fn(),
      onImputeMissingValues: vi.fn(),
      onEnableRowAudit: vi.fn(),
      onApplyRecommended: vi.fn<(options: SafeCorrectionOptions) => void>(),
      onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(),
      onRecipeDraftChange: vi.fn(),
      onUndo: vi.fn(),
      onRedo: vi.fn(),
    };
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "idle" }}
      historyStatus={{ ...EMPTY_HISTORY, canRedo: true }}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);

    expect(screen.getByRole("heading", { name: "Analizando tus datos" })).toBeInTheDocument();
    expect(screen.getByText("En cuanto termine verás los cambios propuestos.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Analizar antes de preparar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Analizar calidad" })).not.toBeInTheDocument();
    // Without the analysis, «Corregir columna por columna» stays and says why it is empty.
    expect(screen.getByText("Disponible cuando termine el análisis")).toBeInTheDocument();
    openColumnCorrections();
    expect(screen.getByText("Las señales por columna aparecen cuando termine el análisis de arriba.")).toBeVisible();
    toggleTransforms();
    expect(screen.getByRole("heading", { name: "Cambiar columnas y tipos" })).toBeVisible();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{
        kind: "loading",
        progress: { operation: "profile", stage: "Columnas", percent: 20 },
        cancelRequested: false,
      }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(callbacks.onCancelProfile).toHaveBeenCalledOnce();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "working", action: "duplicates" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(callbacks.onCancelPrepare).toHaveBeenCalledOnce();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "working", action: "duplicates", cancelRequested: true }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    expect(screen.getByRole("button", { name: "Cancelando…" })).toBeDisabled();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "idle" }}
      changeStatus={{ kind: "cancelled", message: "Preparación cancelada." }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    expect(screen.getByText("Preparación cancelada.")).toBeInTheDocument();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{
        kind: "loading",
        progress: { operation: "profile", stage: "Columnas", percent: 20 },
        cancelRequested: true,
      }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    expect(screen.getByRole("button", { name: "Cancelando…" })).toBeDisabled();

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    openTextAndRows();
    fireEvent.click(screen.getByLabelText("nombre"));
    fireEvent.click(screen.getByLabelText("nombre"));
    fireEvent.click(screen.getByLabelText("nombre"));
    fireEvent.click(screen.getByLabelText("Eliminar acentos"));
    fireEvent.click(screen.getByRole("button", { name: "Normalizar 1 columna" }));
    expect(callbacks.onNormalizeText).toHaveBeenCalledWith(["nombre"], false);
    // The email column (20 % empty) is not filled: identifiers and personal data never are (RV17);
    // the fully numeric text column «cantidad» is proposed for typing (RV18).
    expect(screen.getByRole("heading", { name: "6 cosas por corregir" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Convertir «cantidad» a número" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Recortar espacios al inicio y al final del texto" })).toBeChecked();
    const beforeAfterToggle = screen.getByRole("button", { name: "Ver antes y después: Recortar espacios al inicio y al final del texto" });
    fireEvent.click(beforeAfterToggle);
    expect(beforeAfterToggle).toHaveAttribute("aria-expanded", "true");
    const beforeAfter = screen.getByRole("region", { name: "Antes y después: Recortar espacios al inicio y al final del texto" });
    expect(beforeAfter).toHaveTextContent("·Ana·");
    fireEvent.click(beforeAfterToggle);
    expect(beforeAfter).not.toBeInTheDocument();
    // Manual mode: one question per screen, then the optional column-name step.
    fireEvent.click(screen.getByRole("button", { name: "Personalizar paso a paso" }));
    expect(screen.getByText("Paso 1 de 7")).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "¿Corregimos los acentos rotos?" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("group", { name: "¿Quitamos la columna vacía?" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: "No, dejarla" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("radio", { name: "No, dejarlas" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    // «Convertir «cantidad» a número»: one column, the question is singular too.
    expect(screen.getByRole("group", { name: "¿Convertimos a número la columna que solo tiene números?" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("group", { name: "¿Normalizamos los nombres de las 2 columnas?" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: "Sí, normalizar" }));
    fireEvent.click(screen.getByRole("button", { name: "Aplicar" }));
    expect(callbacks.onApplyRecommended).toHaveBeenCalledWith({
      trimText: false,
      normalizeSentinels: true,
      normalizeColumnNames: true,
      removeDuplicates: true,
      imputeMissing: false,
      castColumns: ["cantidad"],
    }, expect.objectContaining({ first: [{ change: "encoding", columns: ["email"] }] }));

    cleanup();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "error", message: "perfil no disponible" }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
    />);
    expect(screen.getByRole("alert")).toHaveTextContent("perfil no disponible");
    // As in Revisar, the way to try again is inside the notice.
    expect(screen.queryByText(/desde el pie/)).not.toBeInTheDocument();
    cleanup();
    const onRetryProfile = vi.fn();
    render(<PreparePhase
      dataset={dataset}
      profileStatus={{ kind: "error", message: "perfil no disponible" }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      {...callbacks}
      onRetryProfile={onRetryProfile}
    />);
    fireEvent.click(within(screen.getByRole("alert")).getByRole("button", { name: "Reintentar análisis" }));
    expect(onRetryProfile).toHaveBeenCalledOnce();
  });

  it("muestra el antes y después del perfil tras aplicar un plan", async () => {
    const onApplyRecommended = vi.fn<(options: SafeCorrectionOptions) => void>();
    const props = {
      dataset,
      datasetRevision: 8,
      profileStatus: { kind: "ready" as const, profile: cleaningSignalsProfile },
      changeStatus: { kind: "idle" as const },
      historyStatus: {
        ...EMPTY_HISTORY,
        entries: [{ id: "before", index: 8, label: "Dataset inicial", isCurrent: true }],
      },
      recipeDraft: null,
      recipeSession: 0,
      onCancelProfile: vi.fn(),
      onRemoveNearDuplicates: vi.fn(),
      onRemoveEmptyRows: vi.fn(),
      onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(),
      onRemoveHighNullColumns: vi.fn(),
      onNormalizeBooleans: vi.fn(),
      onImputeMissingValues: vi.fn(),
      onEnableRowAudit: vi.fn(),
      onApplyRecommended,
      onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(),
      onRecipeDraftChange: vi.fn(),
      onUndo: vi.fn(),
      onRedo: vi.fn(),
    };
    const { rerender } = render(<PreparePhase {...props} />);

    fireEvent.click(await screen.findByRole("button", { name: "Aplicar 6 cambios" }));
    expect(onApplyRecommended).toHaveBeenCalledOnce();

    const afterProfile: DatasetProfile = {
      ...cleaningSignalsProfile,
      rowCount: 4,
      duplicateRowCount: 0,
      columns: cleaningSignalsProfile.columns.map((column) => ({
        ...column,
        nullCount: 0,
        sentinelCount: 0,
        invalidTypeCount: 0,
      })),
    };
    // UX-10: while the new profile is computed, the result and «Deshacer»
    // are already there; the figures follow.
    const applied = {
      kind: "applied" as const,
      message: "Propuesta aplicada: se retiraron 1 filas duplicadas exactas y 1 columna convertida a número.",
      changes: ["1 fila duplicada quitada", "1 columna convertida a número"],
    };
    rerender(<PreparePhase
      {...props}
      datasetRevision={9}
      profileStatus={{ kind: "loading", progress: { operation: "profile", stage: "Analizando columnas", percent: 40 }, cancelRequested: false }}
      changeStatus={applied}
      historyStatus={{ ...props.historyStatus, canUndo: true }}
    />);
    const early = screen.getByRole("region", { name: "Listo: cambios aplicados" });
    expect(early).toHaveTextContent("Calculando las cifras de antes y después");
    expect(within(early).getByRole("button", { name: "Deshacer estos cambios" })).toBeEnabled();

    rerender(<PreparePhase
      {...props}
      datasetRevision={9}
      profileStatus={{ kind: "ready", profile: afterProfile }}
      changeStatus={{
        kind: "applied",
        message: "Propuesta aplicada: se retiraron 1 filas duplicadas exactas y 1 columna convertida a número.",
        changes: ["1 fila duplicada quitada", "1 columna convertida a número"],
      }}
      historyStatus={{
        ...props.historyStatus,
        canUndo: true,
        entries: [
          { id: "after", index: 9, label: "Aplicar la propuesta", isCurrent: true },
        ],
      }}
    />);

    const result = screen.getByRole("region", { name: "Listo: cambios aplicados" });
    expect(result).toHaveTextContent(/Filas\s*5 → 4/);
    expect(result).toHaveTextContent(/Filas duplicadas\s*1 → 0/);
    expect(result).toHaveTextContent(/Nulos y marcadores «sin dato»\s*\d+ → 0/);
    expect(within(result).getByRole("list", { name: "Cambios aplicados" })).toHaveTextContent(
      "1 fila duplicada quitada1 columna convertida a número",
    );
    // Figures that did not move are left out.
    expect(result).not.toHaveTextContent("Columnas");
    // FUN-11: Deshacer from the history panel changes the revision and the
    // result screen gives way to the proposal.
    rerender(<PreparePhase {...props} datasetRevision={10} profileStatus={{ kind: "ready", profile: afterProfile }} />);
    expect(screen.queryByRole("region", { name: "Listo: cambios aplicados" })).not.toBeInTheDocument();
    rerender(<PreparePhase
      {...props}
      datasetRevision={9}
      profileStatus={{ kind: "ready", profile: afterProfile }}
      historyStatus={{ ...props.historyStatus, canUndo: true }}
    />);
    fireEvent.click(within(screen.getByRole("region", { name: "Listo: cambios aplicados" })).getByRole("button", { name: "Deshacer estos cambios" }));
    expect(props.onUndo).toHaveBeenCalledOnce();
    expect(screen.queryByRole("region", { name: "Listo: cambios aplicados" })).not.toBeInTheDocument();
  });

  it("un plan cancelado no se atribuye el siguiente cambio (FUN-F2-24)", async () => {
    const props = {
      dataset,
      datasetRevision: 8,
      profileStatus: { kind: "ready" as const, profile: cleaningSignalsProfile },
      changeStatus: { kind: "idle" as const },
      historyStatus: EMPTY_HISTORY,
      recipeDraft: null,
      recipeSession: 0,
      onCancelProfile: vi.fn(),
      onRemoveEmptyRows: vi.fn(),
      onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(),
      onRemoveHighNullColumns: vi.fn(),
      onNormalizeBooleans: vi.fn(),
      onImputeMissingValues: vi.fn(),
      onEnableRowAudit: vi.fn(),
      onApplyRecommended: vi.fn(),
      onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(),
      onRecipeDraftChange: vi.fn(),
      onUndo: vi.fn(),
      onRedo: vi.fn(),
    };
    const { rerender } = render(<PreparePhase {...props} />);
    fireEvent.click(await screen.findByRole("button", { name: "Aplicar 6 cambios" }));
    rerender(<PreparePhase {...props} changeStatus={{ kind: "cancelled", message: "Preparación cancelada." }} />);

    // Another action moves the revision by one: it is not the plan's result.
    rerender(<PreparePhase
      {...props}
      datasetRevision={9}
      profileStatus={{ kind: "ready", profile: { ...cleaningSignalsProfile, rowCount: 4, duplicateRowCount: 0 } }}
      changeStatus={{ kind: "applied", message: "Se eliminó 1 fila duplicada adicional." }}
    />);
    expect(screen.queryByRole("region", { name: "Listo: cambios aplicados" })).not.toBeInTheDocument();
  });

  it("al cambiar de pestaña conserva la edición a medias sin publicarla como borrador (UX-13)", () => {
    const props = {
      dataset,
      datasetRevision: 8,
      profileStatus: { kind: "ready" as const, profile: cleaningSignalsProfile },
      changeStatus: { kind: "idle" as const },
      historyStatus: EMPTY_HISTORY,
      recipeDraft: null,
      recipeSession: 0,
      onCancelProfile: vi.fn(),
      onRemoveEmptyRows: vi.fn(),
      onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(),
      onRemoveHighNullColumns: vi.fn(),
      onNormalizeBooleans: vi.fn(),
      onImputeMissingValues: vi.fn(),
      onEnableRowAudit: vi.fn(),
      onApplyRecommended: vi.fn(),
      onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(),
      onRecipeDraftChange: vi.fn(),
      onUndo: vi.fn(),
      onRedo: vi.fn(),
    };
    const restored: LoadedRecipe = {
      version: 1,
      name: "Limpieza persistida",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
    };
    render(<PreparePhase {...props} recipeDraft={restored} />);
    toggleTransforms();
    fireEvent.change(screen.getByRole("textbox", { name: "Nuevo nombre 1" }), { target: { value: "" } });
    // Closing «Transformar columnas» unmounts the editor; opening it again restores the edit.
    toggleTransforms();
    expect(screen.getByText("Transformar columnas").closest("details")).not.toHaveAttribute("open");
    expect(screen.queryByRole("textbox", { name: "Nuevo nombre 1" })).not.toBeInTheDocument();
    toggleTransforms();

    // UX-13: the unfinished edit comes back; the project draft stays the last
    // valid one, and the recipe cannot be applied while it is invalid.
    expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue("");
    expect(props.onRecipeDraftChange).not.toHaveBeenCalled();
  });

  it("al salir de Preparar y volver se recupera la edición a medias (UX-13)", () => {
    const props = {
      dataset,
      datasetRevision: 8,
      profileStatus: { kind: "ready" as const, profile: cleaningSignalsProfile },
      changeStatus: { kind: "idle" as const },
      historyStatus: EMPTY_HISTORY,
      recipeDraft: { version: 1 as const, name: "Limpieza", savedAt: "2026-08-21T00:00:00Z", recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] } },
      recipeSession: 0,
      onCancelProfile: vi.fn(), onRemoveEmptyRows: vi.fn(), onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(), onRemoveHighNullColumns: vi.fn(), onNormalizeBooleans: vi.fn(), onImputeMissingValues: vi.fn(),
      onEnableRowAudit: vi.fn(), onApplyRecommended: vi.fn(), onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(), onRecipeDraftChange: vi.fn(), onUndo: vi.fn(), onRedo: vi.fn(),
    };
    let kept: SavedRecipe | null = null;
    const view = render(<PreparePhase {...props} recipeEdit={kept} onRecipeEditChange={(draft) => { kept = draft; }} />);
    toggleTransforms();
    fireEvent.change(screen.getByRole("textbox", { name: "Nuevo nombre 1" }), { target: { value: "" } });
    view.unmount();
    expect(kept).not.toBeNull();
    render(<PreparePhase {...props} recipeEdit={kept} onRecipeEditChange={(draft) => { kept = draft; }} />);
    toggleTransforms();
    expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue("");
    expect(props.onRecipeDraftChange).not.toHaveBeenCalled();
  });

  it("no ofrece rellenar con Desconocido ni imputar columnas personales o identificadores (FUN-47)", () => {
    const personalDataset: DatasetPreview = {
      ...dataset,
      columns: [{ name: "correo", dataType: "String" }, { name: "cliente_id", dataType: "String" }],
      columnCount: 2,
      rows: [["a@b.c", "C1"], [null, null]],
    };
    const base = cleaningSignalsProfile.columns[5];
    const textColumn = (name: string, privacySignal: "email" | "identifier") => ({
      ...base, name, dataType: "String", nullCount: 1, completenessPercentage: 50, privacySignal,
      outlierCount: 0, suggestedType: null, typeMatchPercentage: null, invalidTypeCount: 0, sentinelCount: 0, encodingIssueCount: 0,
      firstQuartile: null, median: null, thirdQuartile: null, mean: null,
    });
    const personalProfile: DatasetProfile = {
      ...cleaningSignalsProfile, rowCount: 2, duplicateRowCount: 0, nearDuplicateRowCount: 0, duplicatePercentage: 0,
      columns: [textColumn("correo", "email"), textColumn("cliente_id", "identifier")],
    };
    render(<PreparePhase
      dataset={personalDataset}
      profileStatus={{ kind: "ready", profile: personalProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}
      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);
    openColumnCorrections();
    expect(screen.queryByRole("button", { name: /como «Desconocido»/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Rellenar hasta/ })).not.toBeInTheDocument();
  });

  it("prioriza correcciones con señal y oculta herramientas sin columnas compatibles", () => {
    const onlyNumericDataset: DatasetPreview = {
      ...dataset,
      columns: [{ name: "amount", dataType: "Int64" }],
      columnCount: 1,
      rows: [["10"], ["20"]],
    };
    const cleanNumericProfile: DatasetProfile = {
      ...cleaningSignalsProfile,
      duplicateRowCount: 0,
      nearDuplicateRowCount: 0,
      duplicatePercentage: 0,
      columns: [{
        ...cleaningSignalsProfile.columns[5],
        name: "amount",
        dataType: "Int64",
        nullCount: 0,
        completenessPercentage: 100,
        outlierCount: 0,
        privacySignal: null,
        suggestedType: null,
        typeMatchPercentage: null,
        invalidTypeCount: 0,
        sentinelCount: 0,
        encodingIssueCount: 0,
      }],
    };
    render(<PreparePhase
      dataset={onlyNumericDataset}
      profileStatus={{ kind: "ready", profile: cleanNumericProfile }}
      changeStatus={{ kind: "idle" }}
      historyStatus={EMPTY_HISTORY}
      recipeDraft={null}
      recipeSession={0}

      onCancelProfile={() => undefined}
      onRemoveEmptyRows={() => undefined}
      onRemoveConstantColumns={() => undefined}
      onRemoveEmptyColumns={() => undefined}
      onRemoveHighNullColumns={() => undefined}
      onNormalizeBooleans={() => undefined}
      onImputeMissingValues={() => undefined}
      onEnableRowAudit={() => undefined}
      onApplyRecommended={() => undefined}
      onNormalizeText={() => undefined}
      onApplyTransforms={() => undefined}
      onRecipeDraftChange={() => undefined}
      onUndo={() => undefined}
      onRedo={() => undefined}
    />);

    expect(screen.getByText("Corregir columna por columna")).toBeInTheDocument();
    expect(screen.getByText("Corregir columna por columna").closest("details")).not.toHaveAttribute("open");
    openColumnCorrections();
    // Columns with nothing to fix do not appear; with none, one line says so.
    expect(screen.getByText("Ninguna columna tiene nada que corregir según el análisis.")).toBeVisible();
    expect(screen.queryByRole("list", { name: "Columnas con algo que corregir" })).not.toBeInTheDocument();
    expect(screen.getByText("No hay nulos ni marcadores «sin dato».")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Filas duplicadas" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Duplicados parecidos" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Eliminar espacios exteriores" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Normalizar texto" })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Tus datos ya están limpios" })).toBeInTheDocument();
    // The analysis found no empty row: only the sentence, no blocked button.
    expect(screen.getByText(/El análisis no encontró ninguna/).closest("details")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Eliminar (hasta \d+ )?filas vacías/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: /Recortar espacios/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: /sin dato/ })).not.toBeInTheDocument();
  });
});

describe("TransformRecipeEditor", () => {
  it("conserva las columnas que el dataset gana sin volver a montar el editor (FUN-26)", () => {
    const props = { busy: false, initialDraft: null, onApply: () => undefined, onDraftChange: () => undefined };
    const view = render(<TransformRecipeEditor {...props} dataset={dataset} />);
    expect(screen.getByText("Todas las columnas")).toBeInTheDocument();
    const grown = {
      ...dataset,
      columnCount: dataset.columnCount + 1,
      columns: [...dataset.columns, { name: "total_con_iva", dataType: "Float64" }],
    };
    view.rerender(<TransformRecipeEditor {...props} dataset={grown} datasetRevision={1} />);
    expect(screen.getByText("Todas las columnas")).toBeInTheDocument();
    const keep = screen.getByRole("group", { name: "Seleccionar columnas a conservar" });
    expect(within(keep).getByLabelText("total_con_iva")).toBeChecked();
  });

  it("explica en lenguaje claro los cambios de grupos y valores atípicos", () => {
    const initialDraft: LoadedRecipe = {
      version: 1,
      name: "Resumen por cliente",
      savedAt: "2026-09-13T00:00:00Z",
      recipe: {
        ...emptyRecipe,
        outlierTreatments: [{ column: "total", action: "impute" }],
        groupSummary: {
          groupBy: ["nombre"],
          aggregations: [{ column: "total", operation: "sum" }],
        },
        contactNormalizations: [{ column: "nombre", kind: "email" }],
      },
    };
    render(<TransformRecipeEditor
      dataset={dataset}
      busy={false}
      initialDraft={initialDraft}
      onApply={() => undefined}
      onDraftChange={() => undefined}
    />);

    expect(screen.getByRole("heading", { name: "Cambiar columnas y tipos" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Cambios estimados al aplicar" })).toBeInTheDocument();
    expect(screen.getByText(/No se puede estimar cuántas filas quedarán/)).toBeInTheDocument();
    expect(screen.getByText(/1 ajuste de valores atípicos · resumen por grupos/)).toBeInTheDocument();
    expect(screen.getByText(/1 limpieza de datos de contacto/)).toBeInTheDocument();

    fireEvent.click(screen.getAllByText("Tratar valores atípicos")[0]);
    expect(screen.getByRole("combobox", { name: "Columna de valores atípicos 1" })).toHaveValue("total");
    expect(screen.getByText(/1,5 veces la distancia entre cuartiles, con al menos 4 valores numéricos válidos/)).toBeInTheDocument();
    expect(screen.getByText(/fuera del rango exacto ±2\^53/)).toBeInTheDocument();

    fireEvent.click(screen.getAllByText("Resumir filas por grupo")[0]);
    expect(screen.getByRole("group", { name: "Columnas para definir los grupos" })).toBeInTheDocument();
    expect(screen.getByText(/Los valores sin dato forman un grupo propio/)).toBeInTheDocument();
    expect(screen.queryByText(/granularidad|outliers|resumen agrupado/i)).not.toBeInTheDocument();
  });

  it("inicializa un borrador restaurado y emite cambios en una sola dirección", async () => {
    const onDraftChange = vi.fn();
    const restored: LoadedRecipe = {
      version: 1,
      name: "Limpieza persistida",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
    };
    render(<TransformRecipeEditor
      dataset={dataset}
      busy={false}
      initialDraft={restored}
      onApply={() => undefined}
      onDraftChange={onDraftChange}
    />);

    expect(screen.getByRole("textbox", { name: "Nombre de la receta" })).toHaveValue("Limpieza persistida");
    expect(screen.getByRole("combobox", { name: "Columna para renombrar 1" })).toHaveValue("nombre");
    expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue("cliente");
    expect(onDraftChange).not.toHaveBeenCalled();

    fireEvent.change(screen.getByRole("textbox", { name: "Nuevo nombre 1" }), { target: { value: "persona" } });
    await waitFor(() => expect(onDraftChange).toHaveBeenCalledWith({
      ...restored,
      version: 2,
      sourceSchema: [{ name: "nombre", dataType: "String" }],
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "persona" }] },
    }));
    expect(onDraftChange).toHaveBeenCalledTimes(1);
  });

  it("conserva el último borrador válido durante una edición transitoria inválida", async () => {
    const onDraftChange = vi.fn();
    const restored: LoadedRecipe = {
      version: 1,
      name: "Limpieza persistida",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
    };
    render(<TransformRecipeEditor
      dataset={dataset}
      busy={false}
      initialDraft={restored}
      onApply={() => undefined}
      onDraftChange={onDraftChange}
    />);

    fireEvent.change(screen.getByRole("textbox", { name: "Nuevo nombre 1" }), {
      target: { value: "" },
    });
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Nuevo nombre 1" })).toHaveValue(""));
    expect(onDraftChange).not.toHaveBeenCalled();

    fireEvent.change(screen.getByRole("textbox", { name: "Nuevo nombre 1" }), {
      target: { value: "persona" },
    });
    await waitFor(() => expect(onDraftChange).toHaveBeenCalledWith({
      ...restored,
      version: 2,
      sourceSchema: [{ name: "nombre", dataType: "String" }],
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "persona" }] },
    }));
    expect(onDraftChange).toHaveBeenCalledTimes(1);
  });

  it("guarda el borrador validado con el nombre visible", async () => {
    const saved: LoadedRecipe = {
      version: 2,
      name: "Mi receta",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
      sourceSchema: [{ name: "nombre", dataType: "String" }],
    };
    const save = vi.spyOn(bridge, "saveTransformRecipe").mockResolvedValue(saved);
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={() => undefined} onDraftChange={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "cliente" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar receta" }));

    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Receta guardada: Mi receta"));
    expect(save).toHaveBeenCalledWith(expect.objectContaining({
      renames: [{ from: "nombre", to: "cliente" }],
    }), "Mi receta", [{ name: "nombre", dataType: "String" }], null);
  });

  it("expone el modo regex seguro de buscar y reemplazar en recetas cargadas", () => {
    const initialDraft: LoadedRecipe = {
      version: 1,
      name: "Regex segura",
      savedAt: "2026-08-30T00:00:00Z",
      recipe: {
        ...emptyRecipe,
        findReplace: {
          scope: "column",
          column: "nombre",
          find: "^(Ana)$",
          replace: "$1",
          regex: true,
        },
      },
    };
    render(<TransformRecipeEditor
      dataset={dataset}
      busy={false}
      initialDraft={initialDraft}
      onApply={() => undefined}
      onDraftChange={() => undefined}
    />);

    fireEvent.click(screen.getAllByText("Buscar y reemplazar")[0]);
    expect(screen.getByRole("checkbox", { name: "Interpretar búsqueda como expresión regular" })).toBeChecked();
    expect(screen.getByText(/expresiones regulares compatibles con Rust/)).toBeInTheDocument();
  });

  it("expone la imputación de outliers en recetas y solicita confirmación", () => {
    const onApply = vi.fn();
    const initialDraft: LoadedRecipe = {
      version: 1,
      name: "Imputación IQR",
      savedAt: "2026-08-29T00:00:00Z",
      recipe: {
        ...emptyRecipe,
        outlierTreatments: [{ column: "total", action: "impute" }],
      },
    };
    render(<TransformRecipeEditor
      dataset={dataset}
      busy={false}
      initialDraft={initialDraft}
      onApply={onApply}
      onDraftChange={() => undefined}
    />);

    expect(screen.getByRole("combobox", { name: "Acción para valores atípicos 1" })).toHaveValue("impute");
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("reemplazarán valores atípicos por la mediana");
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      outlierTreatments: [{ column: "total", action: "impute" }],
    }));
  });

  it("avisa antes de aplicar una conversión que puede dejar celdas nulas (FUN-F2-19)", () => {
    const onApply = vi.fn();
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={onApply} onDraftChange={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Tipo destino 1"), { target: { value: "integer" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));

    expect(onApply).not.toHaveBeenCalled();
    expect(screen.getByRole("alertdialog")).toHaveTextContent("dejarán nulas las celdas que no encajen");
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({ casts: [{ column: "nombre", target: "integer" }] }));
  });

  it("convierte a decimal un texto con coma decimal cuando se elige (PROD-11)", () => {
    const onApply = vi.fn();
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={onApply} onDraftChange={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Columna para convertir 1"), { target: { value: "nombre" } });
    expect(screen.queryByLabelText("Separador decimal 1")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Tipo destino 1"), { target: { value: "decimal" } });
    fireEvent.change(screen.getByLabelText("Separador decimal 1"), { target: { value: "comma" } });
    expect(screen.queryByText(/decimal usa punto/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      casts: [{ column: "nombre", target: "decimal", decimalSeparator: "comma" }],
    }));
  });

  it("interpone el alertdialog antes de aplicar filtros destructivos", () => {
    const onApply = vi.fn();
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={onApply} onDraftChange={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: "+ Añadir filtro AND" }));
    fireEvent.change(screen.getByLabelText("Columna del filtro 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Valor del filtro 1"), { target: { value: "Ana" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));

    expect(onApply).not.toHaveBeenCalled();
    expect(screen.getByRole("alertdialog")).toHaveTextContent("La receta aplicará 1 filtro sobre 2 filas actuales");
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y aplicar" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      filters: [{ column: "nombre", operator: "eq", value: "Ana" }],
    }));
  });

  it("descarta una confirmación cuando cambia la revisión y permite revisar la nueva", () => {
    const onApply = vi.fn();
    const onDraftChange = vi.fn();
    const { rerender } = render(<TransformRecipeEditor
      dataset={dataset}
      datasetRevision={4}
      busy={false}
      initialDraft={null}
      onApply={onApply}
      onDraftChange={onDraftChange}
    />);

    fireEvent.click(screen.getByRole("button", { name: "+ Añadir filtro AND" }));
    fireEvent.change(screen.getByLabelText("Columna del filtro 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Valor del filtro 1"), { target: { value: "Ana" } });
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("2 filas actuales");

    const changedDataset = { ...dataset, rowCount: 7 };
    rerender(<TransformRecipeEditor
      dataset={changedDataset}
      datasetRevision={5}
      busy={false}
      initialDraft={null}
      onApply={onApply}
      onDraftChange={onDraftChange}
    />);

    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("dataset cambió mientras revisabas");
    expect(onApply).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    expect(screen.getByRole("alertdialog")).toHaveTextContent("7 filas actuales");
    fireEvent.click(screen.getByRole("button", { name: "Confirmar y aplicar" }));
    expect(onApply).toHaveBeenCalledOnce();
  });

  it("confirma antes de reemplazar un borrador al cargar receta", async () => {
    const loaded: LoadedRecipe = {
      version: 1,
      name: "Receta cargada",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
    };
    vi.spyOn(bridge, "pickTransformRecipe").mockResolvedValue(loaded);
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={() => undefined} onDraftChange={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "borrador" } });
    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));

    await waitFor(() => expect(confirm).toHaveBeenCalledOnce());
    expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("borrador");
    expect(screen.queryByText(/Receta cargada:/)).not.toBeInTheDocument();
  });

  it("exige un mapeo explícito para una columna ausente y no aplica la receta antes de confirmarlo", async () => {
    const onApply = vi.fn();
    const loaded: LoadedRecipe = {
      version: 1,
      name: "Receta con esquema anterior",
      savedAt: "2026-09-01T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre_cliente", to: "cliente" }] },
    };
    vi.spyOn(bridge, "pickTransformRecipe").mockResolvedValue(loaded);
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={onApply} onDraftChange={() => undefined} />);

    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));
    expect(await screen.findByRole("heading", { name: "Revisar columnas de la receta" })).toBeInTheDocument();
    const mapping = screen.getByRole("combobox", { name: "Columna nueva para nombre_cliente" });
    expect(mapping).toHaveValue("");
    expect(screen.getByRole("button", { name: "Confirmar mapeo y cargar" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Aplicar receta" })).toBeDisabled();
    expect(onApply).not.toHaveBeenCalled();

    fireEvent.change(mapping, { target: { value: "nombre" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirmar mapeo y cargar" }));
    expect(screen.getByLabelText("Columna para renombrar 1")).toHaveValue("nombre");
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      renames: [{ from: "nombre", to: "cliente" }],
    }));
  });

  it("exige revisar el cambio de tipo en una columna referenciada por una receta v2", async () => {
    const loaded: LoadedRecipe = {
      version: 2,
      name: "Filtro periódico",
      savedAt: "2026-09-01T00:00:00Z",
      recipe: { ...emptyRecipe, filters: [{ column: "total", operator: "eq", value: "10" }] },
      sourceSchema: [{ name: "total", dataType: "String" }],
    };
    const onDraftChange = vi.fn();
    vi.spyOn(bridge, "pickTransformRecipe").mockResolvedValue(loaded);
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={() => undefined} onDraftChange={onDraftChange} />);

    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));
    expect(await screen.findByRole("heading", { name: "Revisar columnas de la receta" })).toBeInTheDocument();
    expect(screen.getByText("El tipo cambió desde String hasta Int64 desde que se guardó la receta.")).toBeInTheDocument();
    const mapping = screen.getByRole("combobox", { name: "Columna nueva para total" });
    expect(mapping).toHaveValue("");
    fireEvent.change(mapping, { target: { value: "total" } });
    fireEvent.click(screen.getByRole("button", { name: "Confirmar mapeo y cargar" }));

    await waitFor(() => expect(onDraftChange).toHaveBeenCalledWith(expect.objectContaining({
      version: 2,
      sourceSchema: [{ name: "total", dataType: "Int64" }],
      recipe: expect.objectContaining({ filters: [{ column: "total", operator: "eq", value: "10" }] }),
    })));
    expect(screen.getByRole("button", { name: "Aplicar receta" })).toBeEnabled();
  });

  it("cancelar una revisión de esquema conserva el borrador actual", async () => {
    const loaded: LoadedRecipe = {
      version: 1,
      name: "Receta incompatible",
      savedAt: "2026-09-01T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre_viejo", to: "cliente" }] },
    };
    vi.spyOn(bridge, "pickTransformRecipe").mockResolvedValue(loaded);
    vi.spyOn(window, "confirm").mockReturnValue(true);
    const onApply = vi.fn();
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={null} onApply={onApply} onDraftChange={() => undefined} />);
    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "nombre" } });
    fireEvent.change(screen.getByLabelText("Nuevo nombre 1"), { target: { value: "borrador" } });
    fireEvent.click(screen.getByRole("button", { name: "Cargar receta" }));

    expect(await screen.findByRole("heading", { name: "Revisar columnas de la receta" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancelar carga" }));
    expect(screen.getByLabelText("Nuevo nombre 1")).toHaveValue("borrador");
    expect(screen.queryByRole("heading", { name: "Revisar columnas de la receta" })).not.toBeInTheDocument();
    expect(onApply).not.toHaveBeenCalled();
  });

  it("permite cerrar una revisión de receta guardada incompatible sin habilitar su aplicación", () => {
    const onApply = vi.fn();
    const initialDraft: LoadedRecipe = {
      version: 1,
      name: "Receta con esquema anterior",
      savedAt: "2026-09-01T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre_cliente", to: "cliente" }] },
    };
    render(<TransformRecipeEditor dataset={dataset} busy={false} initialDraft={initialDraft} onApply={onApply} onDraftChange={() => undefined} />);

    expect(screen.getByRole("heading", { name: "Revisar columnas de la receta" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancelar carga" }));
    expect(screen.queryByRole("heading", { name: "Revisar columnas de la receta" })).not.toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Corrígelas manualmente antes de guardarla o aplicarla.");
    expect(screen.getByRole("button", { name: "Aplicar receta" })).toBeDisabled();

    fireEvent.change(screen.getByLabelText("Columna para renombrar 1"), { target: { value: "nombre" } });
    expect(screen.queryByRole("heading", { name: "Revisar columnas de la receta" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar receta" }));
    expect(onApply).toHaveBeenCalledWith(expect.objectContaining({
      renames: [{ from: "nombre", to: "cliente" }],
    }));
  });

  it("asocia el motivo de ocupado a los plegables mientras cambia el dataset (AUD-059)", () => {
    const common = {
      dataset, profileStatus: { kind: "idle" } as const, historyStatus: EMPTY_HISTORY, recipeDraft: null, recipeSession: 0,
      onCancelProfile: vi.fn(), onCancelPrepare: vi.fn(), onRemoveEmptyRows: vi.fn(), onRemoveConstantColumns: vi.fn(),
      onRemoveEmptyColumns: vi.fn(), onRemoveHighNullColumns: vi.fn(), onRemoveIdentifierColumns: vi.fn(),
      onRemovePersonalColumns: vi.fn(), onNormalizeBooleans: vi.fn(), onFixEncoding: vi.fn(),
      onImputeMissingValues: vi.fn(), onEnableRowAudit: vi.fn(), onApplyRecommended: vi.fn(), onNormalizeText: vi.fn(),
      onApplyTransforms: vi.fn(), onRecipeDraftChange: vi.fn(), onUndo: vi.fn(), onRedo: vi.fn(),
    };
    render(<PreparePhase {...common} changeStatus={{ kind: "working", action: "duplicates" }} />);
    const tools = () => Array.from(document.querySelectorAll(".prepare-more > details"));
    expect(tools().length).toBeGreaterThan(0);
    for (const tool of tools()) expect(tool).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByRole("complementary", { name: "Historial de cambios" })).toHaveAttribute("aria-describedby", "busy-reason");
    cleanup();
    render(<PreparePhase {...common} changeStatus={{ kind: "idle" }} />);
    for (const tool of tools()) expect(tool).not.toHaveAttribute("aria-describedby");
    expect(screen.getByRole("complementary", { name: "Historial de cambios" })).not.toHaveAttribute("aria-describedby");
  });
});

describe("PreparePhase acciones con cifra y foco", () => {
  const callbacks = () => ({
    onCancelProfile: vi.fn(),
    onRemoveEmptyRows: vi.fn(),
    onRemoveConstantColumns: vi.fn(),
    onRemoveEmptyColumns: vi.fn(),
    onRemoveHighNullColumns: vi.fn(),
    onNormalizeBooleans: vi.fn(),
    onImputeMissingValues: vi.fn(),
    onEnableRowAudit: vi.fn(),
    onApplyRecommended: vi.fn(),
    onNormalizeText: vi.fn(),
    onApplyTransforms: vi.fn(),
    onRecipeDraftChange: vi.fn(),
    onUndo: vi.fn(),
    onRedo: vi.fn(),
  });

  it("«Eliminar filas vacías» dice cuántas como mucho y, si el análisis no encontró ninguna, solo lo dice", () => {
    const props = callbacks();
    const { rerender } = render(<PreparePhase dataset={dataset} profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "idle" }} historyStatus={EMPTY_HISTORY} recipeDraft={null} recipeSession={0} {...props} />);
    openTextAndRows();
    expect(screen.getByText(/El análisis no encontró ninguna/)).toBeVisible();
    expect(screen.queryByRole("button", { name: /filas vacías/ })).not.toBeInTheDocument();

    const gappy: DatasetProfile = {
      ...cleaningSignalsProfile,
      columns: cleaningSignalsProfile.columns.slice(0, 2).map((column) => ({ ...column, nullCount: 2, emptyCount: 1 })),
    };
    rerender(<PreparePhase dataset={dataset} profileStatus={{ kind: "ready", profile: gappy }}
      changeStatus={{ kind: "idle" }} historyStatus={EMPTY_HISTORY} recipeDraft={null} recipeSession={0} {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "Eliminar hasta 3 filas vacías" }));
    expect(props.onRemoveEmptyRows).toHaveBeenCalledOnce();
  });

  it("bajo la propuesta hay un solo nivel de plegables, cada uno con el aviso de ocupado", () => {
    const props = callbacks();
    const draft: LoadedRecipe = {
      version: 1, name: "Con renombre", savedAt: "2026-11-14T00:00:00Z",
      recipe: { ...emptyRecipe, renames: [{ from: "nombre", to: "cliente" }] },
    };
    render(<PreparePhase dataset={dataset} profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "working", action: "trim" }} historyStatus={EMPTY_HISTORY} recipeDraft={draft} recipeSession={0} {...props} />);

    const more = screen.getByRole("region", { name: "Más cambios" });
    const tools = Array.from(more.querySelectorAll<HTMLDetailsElement>(":scope > details"));
    expect(tools.map((tool) => tool.querySelector(":scope > summary > span")?.textContent)).toEqual([
      "Corregir columna por columna",
      "Limpiar texto y filas",
      "Transformar columnas",
      "Medir el efecto de los cambios",
    ]);
    expect(screen.queryByRole("tab")).not.toBeInTheDocument();
    for (const tool of tools) expect(tool).toHaveAttribute("aria-describedby", "busy-reason");

    toggleTransforms();
    for (const tool of tools) tool.open = true;
    // Inside a disclosure only help and the editor's form groups may fold.
    const nested = Array.from(more.querySelectorAll("details details")).filter((details) =>
      !details.matches(".missing-data-plan__help, .cleaning-signals__more, .transform-recipe__group, .transform-advisor__recovery")
      && !details.closest(".revision-comparison__result"));
    expect(nested).toEqual([]);
    expect(more.querySelector("details details details")).toBeNull();
    expect(screen.getByRole("heading", { name: "Columnas con algo que corregir" })).toBeVisible();
  });

  it("mientras trabaja, las acciones de las señales siguen enfocables y no actúan", () => {
    const props = callbacks();
    render(<PreparePhase dataset={dataset} profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
      changeStatus={{ kind: "working", action: "trim" }} historyStatus={EMPTY_HISTORY} recipeDraft={null} recipeSession={0} {...props} />);
    openColumnCorrections();
    const constant = screen.getByRole("button", { name: "Eliminar columna «estado»" });
    expect(constant).toBeEnabled();
    expect(constant).toHaveAttribute("aria-disabled", "true");
    expect(constant).toHaveAttribute("aria-describedby", "busy-reason");
    fireEvent.click(constant);
    expect(props.onRemoveConstantColumns).not.toHaveBeenCalled();
  });

  it("tras «Deshacer» en la línea de resultado, el foco vuelve a ella con «Rehacer»", () => {
    const props = callbacks();
    const history: HistoryState = {
      ...EMPTY_HISTORY,
      canUndo: true,
      currentIndex: 1,
      entryCount: 2,
      entries: [
        { id: "v0", index: 0, label: "Dataset cargado", isCurrent: false },
        { id: "v1", index: 1, label: "Recortar espacios", isCurrent: true },
      ],
    };
    const base = { dataset, profileStatus: { kind: "idle" as const }, recipeDraft: null, recipeSession: 0, ...props };
    const { rerender } = render(<PreparePhase {...base} changeStatus={{ kind: "applied", message: "Se recortaron espacios en 2 celdas." }} historyStatus={history} />);
    const line = screen.getByLabelText("Resultado del último cambio");
    fireEvent.click(within(line).getByRole("button", { name: "Deshacer este cambio" }));
    expect(props.onUndo).toHaveBeenCalledOnce();

    rerender(<PreparePhase {...base} changeStatus={{ kind: "working", action: "undo" }} historyStatus={history} />);
    expect(screen.queryByLabelText("Resultado del último cambio")).not.toBeInTheDocument();
    rerender(<PreparePhase {...base}
      changeStatus={{ kind: "applied", message: "Se deshizo «Recortar espacios».", origin: "undo" }}
      historyStatus={{ ...history, canUndo: false, canRedo: true, currentIndex: 0, entries: history.entries.map((entry) => ({ ...entry, isCurrent: entry.index === 0 })) }} />);
    expect(screen.getByRole("button", { name: "Rehacer el cambio deshecho" })).toHaveFocus();
    // Three ways back, three different names.
    expect(screen.queryByRole("button", { name: "Deshacer este cambio" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Rehacer" })).toBeInTheDocument();
  });
});

describe("PreparePhase con las herramientas plegadas («Más»)", () => {
  const history: HistoryState = {
    ...EMPTY_HISTORY,
    canUndo: true,
    entryCount: 1,
    entries: [{ id: "h0", index: 0, label: "Dataset cargado", isCurrent: true }],
  };
  function phase(extra: Partial<Parameters<typeof PreparePhase>[0]> = {}) {
    return (
      <PreparePhase
        dataset={dataset}
        profileStatus={{ kind: "ready", profile: cleaningSignalsProfile }}
        changeStatus={{ kind: "idle" }}
        historyStatus={history}
        recipeDraft={null}
        recipeSession={0}
        collapseTools
        onCancelProfile={() => undefined}
        onRemoveEmptyRows={() => undefined}
        onRemoveConstantColumns={() => undefined}
        onRemoveEmptyColumns={() => undefined}
        onRemoveHighNullColumns={() => undefined}
        onNormalizeBooleans={() => undefined}
        onImputeMissingValues={() => undefined}
        onEnableRowAudit={() => undefined}
        onApplyRecommended={() => undefined}
        onNormalizeText={() => undefined}
        onApplyTransforms={() => undefined}
        onRecipeDraftChange={() => undefined}
        onUndo={() => undefined}
        onRedo={() => undefined}
        {...extra}
      />
    );
  }
  const shownTools = () => Array.from(document.querySelectorAll<HTMLElement>('[id^="prepare-tool-"]:not(h3)'))
    .filter((tool) => !tool.closest("[hidden]"))
    .map((tool) => tool.id);

  it("solo muestra la propuesta hasta que se pide una herramienta", () => {
    render(phase());
    expect(screen.getByRole("heading", { level: 2, name: "Limpia tus datos" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Más cambios" })).not.toBeInTheDocument();
    expect(screen.queryByRole("complementary", { name: "Historial de cambios" })).not.toBeInTheDocument();
    expect(shownTools()).toEqual([]);
  });

  it("muestra solo la herramienta pedida, con título, foco y «Cerrar»", () => {
    const onRequestedToolHandled = vi.fn();
    const { rerender } = render(phase({ requestedTool: "text", onRequestedToolHandled }));
    expect(onRequestedToolHandled).toHaveBeenCalledOnce();
    expect(shownTools()).toEqual(["prepare-tool-text"]);
    expect(screen.getByRole("heading", { name: "Limpiar texto y filas" })).toHaveFocus();
    // Asking again after App cleared the request, and switching keeps what was typed.
    fireEvent.click(screen.getByLabelText("nombre"));
    rerender(phase({ requestedTool: null, onRequestedToolHandled }));
    expect(shownTools()).toEqual(["prepare-tool-text"]);
    rerender(phase({ requestedTool: "measure", onRequestedToolHandled }));
    expect(shownTools()).toEqual(["prepare-tool-measure"]);
    rerender(phase({ requestedTool: "text", onRequestedToolHandled }));
    expect(screen.getByLabelText("nombre")).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "Cerrar «Limpiar texto y filas»" }));
    expect(shownTools()).toEqual([]);
    expect(screen.getByRole("heading", { name: "6 cosas por corregir" })).toHaveFocus();
  });

  it("monta el editor de transformaciones solo mientras se pide", () => {
    const { rerender } = render(phase({ requestedTool: "transform" }));
    expect(screen.getByRole("heading", { name: "Cambiar columnas y tipos" })).toBeVisible();
    rerender(phase({ requestedTool: "measure" }));
    expect(screen.queryByRole("heading", { name: "Cambiar columnas y tipos" })).not.toBeInTheDocument();
  });

  it("el historial es una herramienta más y su aviso existe una sola vez aunque esté oculto", () => {
    const applied = { kind: "applied" as const, message: "Se recortaron 2 celdas." };
    const { rerender } = render(phase({ changeStatus: applied }));
    const announced = () => screen.getAllByRole("status").filter((node) => node.textContent?.includes(applied.message));
    expect(announced()).toHaveLength(1);
    expect(announced()[0]!.closest("[hidden]")).toBeNull();
    rerender(phase({ changeStatus: applied, requestedTool: "history" }));
    expect(screen.getByRole("complementary", { name: "Historial de cambios" })).toHaveFocus();
    expect(announced()).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Cerrar historial" }));
    expect(screen.queryByRole("complementary", { name: "Historial de cambios" })).not.toBeInTheDocument();
  });

  it("abrir el historial no cambia el aviso ya leído, y sin plegar abre el plegable pedido", () => {
    const changeStatus = { kind: "applied" as const, message: "Se recortaron 2 celdas." };
    const historyStatus: HistoryState = {
      ...history,
      lastChange: { nulledCellCount: 0, removedRowCount: 0, reversible: true } as HistoryState["lastChange"],
    };
    const { rerender } = render(phase({ changeStatus, historyStatus }));
    const region = screen.getAllByRole("status").find((node) => node.textContent?.includes(changeStatus.message))!;
    const spoken = region.textContent;
    rerender(phase({ changeStatus, historyStatus, requestedTool: "history" }));
    expect(region.textContent).toBe(spoken);

    cleanup();
    const onRequestedToolHandled = vi.fn();
    render(phase({ collapseTools: false, requestedTool: "measure", onRequestedToolHandled }));
    const summary = screen.getByText("Medir el efecto de los cambios").closest("summary")!;
    expect(summary.closest("details")).toHaveAttribute("open");
    expect(summary).toHaveFocus();
    expect(onRequestedToolHandled).toHaveBeenCalledOnce();
  });

  it("pedir «Combinar» sin comparación no falla y no muestra nada", () => {
    const onRequestedToolHandled = vi.fn();
    render(phase({ requestedTool: "combine", onRequestedToolHandled }));
    expect(onRequestedToolHandled).toHaveBeenCalledOnce();
    expect(shownTools()).toEqual([]);
  });

  it("«cosas que decides tú» llega plegado, abre la columna y permite volver a cargar", () => {
    const comma: DatasetProfile = {
      ...cleaningSignalsProfile,
      columns: cleaningSignalsProfile.columns.map((column) => (column.name === "cantidad" ? { ...column, commaDecimalCount: 5, suggestedType: null } : column)),
    };
    const onReturnToLoad = vi.fn();
    render(phase({ profileStatus: { kind: "ready", profile: comma }, onReturnToLoad }));
    const summary = screen.getByText(/cosas que decides tú$/);
    expect(summary.closest("details")).not.toHaveAttribute("open");
    fireEvent.click(summary);
    const list = screen.getByRole("list", { name: "Cosas que decides tú" });
    expect(list).toHaveTextContent("5 celdas con coma decimal leídas como texto en «cantidad»");
    expect(list).toHaveTextContent("«Decimal coma · miles punto»");
    expect(list).toHaveTextContent("1 columna con datos personales: «email»");
    fireEvent.click(screen.getByRole("button", { name: "Volver a cargar con coma decimal" }));
    expect(onReturnToLoad).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Ver datos personales" }));
    expect(shownTools()).toEqual(["prepare-tool-columns"]);
    expect(screen.getByRole("heading", { name: "Corregir columna por columna" })).toHaveFocus();
    fireEvent.click(screen.getByRole("button", { name: "Ver nulos" }));
    expect(document.getElementById("prepare-quality-missingValues")).toHaveFocus();
  });

  it("no cuenta dos veces lo que rellena la propuesta, ni la columna _cambios; sin nada que decidir no hay lista", async () => {
    const base = cleaningSignalsProfile.columns[0]!;
    const plain = {
      ...base, sentinelCount: 0, suggestedType: null, invalidTypeCount: 0, encodingIssueCount: 0, privacySignal: null,
      emptyCount: 0, typeMatchPercentage: null,
    };
    const filled = { ...plain, name: "categoria", nullCount: 4, uniqueCount: 3, averageLength: 5 };
    const unfilled = { ...plain, name: "comentario", nullCount: 9, uniqueCount: 100, averageLength: 80, nonFiniteCount: 2 };
    const audit = { ...plain, name: "_cambios", nullCount: 7 };
    const profile: DatasetProfile = { ...cleaningSignalsProfile, rowCount: 200, columns: [filled, unfilled, audit] };
    const wide: DatasetPreview = {
      ...dataset, columnCount: 3, rows: [],
      columns: profile.columns.map((column) => ({ name: column.name, dataType: "String" })),
    };
    const { rerender } = render(phase({ dataset: wide, profileStatus: { kind: "ready", profile } }));
    expect(await screen.findByRole("checkbox", { name: "Rellenar 4 nulos en 1 columna" })).toBeInTheDocument();
    const list = screen.getByRole("list", { name: "Cosas que decides tú", hidden: true });
    expect(list).toHaveTextContent("9 nulos en 1 columna que la propuesta no rellena");
    expect(list).toHaveTextContent("2 valores no finitos (NaN o infinito) en «comentario»");

    rerender(phase({ dataset: wide, profileStatus: { kind: "ready", profile: { ...profile, duplicateRowCount: 0, duplicatePercentage: 0, columns: [{ ...filled, nullCount: 0, untrimmedCount: 0 }] } } }));
    expect(screen.queryByText(/que decides tú/)).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Tus datos ya están limpios" })).toBeInTheDocument();
  });
});
