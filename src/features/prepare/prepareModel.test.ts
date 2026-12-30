import { describe, expect, it } from "vitest";

import type { DatasetProfile, TransformRecipe } from "../../bridge";
import {
  EMPTY_HISTORY,
  formatChangeSummary,
  appliedPlanChanges,
  changeProgressMessage,
  isLoadedRecipe,
  numericConversionCandidates,
  requiresImpactConfirmation,
} from "./prepareModel";

const emptyRecipe: TransformRecipe = {
  renames: [],
  casts: [],
  dateParses: [],
  filters: [],
  calculatedColumn: null,
  findReplace: null,
  keepColumns: null,
  splitColumn: null,
  mergeColumns: null,
  outlierTreatments: [],
  groupSummary: null,
  contactNormalizations: [],
  textExtractions: [],
};

describe("modelo de preparación", () => {
  it("«Convertir números» considera columnas con más del 90 % de valores numéricos, no exactamente 90", () => {
    const profile = {
      rowCount: 10,
      columns: [90, 90.1, 100].map((typeMatchPercentage) => ({
        name: `c${typeMatchPercentage}`,
        dataType: "String",
        suggestedType: "integer",
        typeMatchPercentage,
        privacySignal: null,
      })),
    } as unknown as DatasetProfile;
    expect(numericConversionCandidates(profile).map((column) => column.name)).toEqual(["c90.1", "c100"]);
  });

  it("parte de un historial disponible pero vacío", () => {
    expect(EMPTY_HISTORY).toMatchObject({
      snapshotsEnabled: true,
      canUndo: false,
      canRedo: false,
      entryCount: 0,
    });
  });

  it("reconoce documentos completos de receta v1 y v2, con o sin esquema legado", () => {
    expect(isLoadedRecipe({
      version: 1,
      name: "Limpieza",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: emptyRecipe,
    })).toBe(true);
    expect(isLoadedRecipe({
      version: 2,
      name: "Receta con esquema",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: emptyRecipe,
      sourceSchema: [{ name: "id", dataType: "Int64" }],
    })).toBe(true);
    expect(isLoadedRecipe({
      version: 2,
      name: "Receta automatizada",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: emptyRecipe,
    })).toBe(true);
    expect(isLoadedRecipe({
      version: 2,
      name: "Esquema incompleto",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: emptyRecipe,
      sourceSchema: [{ name: "id", dataType: "" }],
    })).toBe(false);
    expect(isLoadedRecipe({
      version: 1,
      name: "v1 con campo v2",
      savedAt: "2026-08-21T00:00:00Z",
      recipe: emptyRecipe,
      sourceSchema: [{ name: "id", dataType: "Int64" }],
    })).toBe(false);
    expect(isLoadedRecipe({ version: 1, name: "Incompleta", savedAt: "ahora", recipe: {} })).toBe(false);
    expect(isLoadedRecipe(null)).toBe(false);
  });

  it("permite aplicar directamente una receta sin impacto destructivo", () => {
    expect(requiresImpactConfirmation({
      ...emptyRecipe,
      renames: [{ from: "nombre", to: "cliente" }],
    })).toBe(false);
  });

  it("pide confirmar conversiones de tipo y de fecha, que pueden dejar celdas nulas (FUN-F2-19)", () => {
    expect(requiresImpactConfirmation({ ...emptyRecipe, casts: [{ column: "importe", target: "integer" }] })).toBe(true);
    expect(requiresImpactConfirmation({ ...emptyRecipe, casts: [{ column: "importe", target: "string" }] })).toBe(false);
    expect(requiresImpactConfirmation({
      ...emptyRecipe,
      dateParses: [{ column: "alta", format: "iso8601", target: "date" }],
    })).toBe(true);
  });

  it("pide confirmar un buscar y reemplazar, que reescribe celdas (FUN-25)", () => {
    expect(requiresImpactConfirmation({
      ...emptyRecipe,
      findReplace: { scope: "all_text_columns", column: null, find: "N/D", replace: "", regex: false },
    })).toBe(true);
  });

  it("mantiene mensajes explícitos para deshacer y rehacer", () => {
    expect(changeProgressMessage("undo")).toBe("Deshaciendo cambio…");
    expect(changeProgressMessage("redo")).toBe("Rehaciendo cambio…");
  });
});

describe("appliedPlanChanges", () => {
  const options = { trimText: true, normalizeSentinels: true, normalizeColumnNames: false, removeDuplicates: true, imputeMissing: true };
  const none = { changedCellCount: 0, renamedColumnCount: 0, removedRowCount: 0, typedColumnCount: 0, datedColumnCount: 0, nullifiedCellCount: 0, mergedCellCount: 0, imputedCellCount: 0 };

  it("lists what the proposal applied, one line per kind, in singular or plural", () => {
    expect(appliedPlanChanges(options, { ...none, changedCellCount: 58, removedRowCount: 5268, typedColumnCount: 2, datedColumnCount: 0, nullifiedCellCount: 0, imputedCellCount: 1 })).toEqual([
      `58 celdas limpiadas (espacios y marcadores «sin dato»)`,
      `${(5268).toLocaleString("es-ES")} filas duplicadas quitadas`,
      "2 columnas convertidas a número",
      "1 nulo rellenado",
    ]);
  });

  it("names the cleaning that was selected and leaves out what changed nothing", () => {
    expect(appliedPlanChanges({ ...options, normalizeSentinels: false }, { ...none, changedCellCount: 1 })).toEqual([
      "1 celda con espacios recortados",
    ]);
    expect(appliedPlanChanges({ ...options, trimText: false }, { ...none, changedCellCount: 3 })).toEqual([
      "3 marcadores «sin dato» convertidos en nulos",
    ]);
    expect(appliedPlanChanges(options, none)).toEqual([]);
    expect(appliedPlanChanges({ ...options, trimText: false }, { ...none, mergedCellCount: 6 })).toEqual([
      "6 celdas unidas a la forma más repetida de su valor",
    ]);
  });

  it("names the computed column", () => {
    expect(appliedPlanChanges(options, { ...none, lineAmountColumn: "Importe" })).toEqual(["Columna «Importe» añadida"]);
  });
});

describe("resumen común de un cambio (PROD-10)", () => {
  it("dice celdas nulas, filas quitadas y si se puede deshacer, con plurales 0/1/N", () => {
    expect(formatChangeSummary({ nulledCellCount: 0, removedRowCount: 0, reversible: true }))
      .toBe("Ninguna celda quedó nula · no se quitaron filas · puedes deshacer el cambio.");
    expect(formatChangeSummary({ nulledCellCount: 1, removedRowCount: 1, reversible: true }))
      .toBe("1 celda quedó nula · se quitó 1 fila · puedes deshacer el cambio.");
    expect(formatChangeSummary({ nulledCellCount: 1200, removedRowCount: 3, reversible: false }))
      .toBe(`${(1200).toLocaleString("es-ES")} celdas quedaron nulas · se quitaron 3 filas · no se puede deshacer porque el historial está desactivado.`);
  });
});
