import { describe, expect, it } from "vitest";

import type { AppliedStep, HistoryState } from "../../bridge";
import { cleaningDecision, recipeWasApplied, recordSteps, syncSteps, taskCleaning, unrepeatedChanges } from "./appliedSteps";
import { EMPTY_HISTORY, ORIGIN_LABEL } from "./prepareModel";
import { savedDateOrder, savedProposalSelection, type ProposalItem } from "./proposalModel";
import { columnsToRename, recipeMismatch } from "./taskPlan";

/** A history whose versions are named by their id; the first is the original. */
function history(ids: string[], currentIndex = ids.length): HistoryState {
  return {
    ...EMPTY_HISTORY,
    currentIndex,
    canUndo: currentIndex > 0,
    entries: ["original", ...ids].map((id, index) => ({
      id, index, label: index === 0 ? ORIGIN_LABEL : `Cambio ${id}`, isCurrent: index === currentIndex,
    })),
  };
}

const nothing = { trimText: false, normalizeSentinels: false, normalizeColumnNames: false, removeDuplicates: false };
const cleaning = (options: Partial<Parameters<typeof cleaningDecision>[0]>, declined: Parameters<typeof cleaningDecision>[1] = []) => ({
  kind: "cleaning" as const, decision: cleaningDecision({ ...nothing, ...options }, declined),
});

describe("lo que una tarea repite", () => {
  it("guarda decisiones y columnas, nunca los valores que se reemplazan", () => {
    const { decision } = cleaning({
      trimText: true,
      mergeValues: [{ column: "ciudad", replacements: [{ from: "medellin", to: "Medellín" }] }],
      lineAmount: { quantity: "cantidad", price: "precio", name: "Importe" },
    }, ["impute"]);
    expect(decision.accepted).toEqual([
      { change: "trim", columns: [] },
      { change: "variants", columns: ["ciudad"] },
      { change: "amount", columns: ["cantidad", "precio"] },
    ]);
    expect(JSON.stringify(decision)).not.toContain("Medellín");
  });

  it("lo deshecho no se repite, y rehacerlo lo devuelve", () => {
    let steps = recordSteps([], [cleaning({ trimText: true })], history(["a"]));
    steps = recordSteps(syncSteps(steps, history(["a", "b"])), [cleaning({ imputeMissing: true, imputeColumns: ["edad"] })], history(["a", "b"]));
    expect(taskCleaning(steps)?.accepted.map(({ change }) => change)).toEqual(["trim", "impute"]);
    steps = syncSteps(steps, history(["a", "b"], 1));
    expect(taskCleaning(steps)?.accepted.map(({ change }) => change)).toEqual(["trim"]);
    expect(taskCleaning(syncSteps(steps, history(["a", "b"], 2)))?.accepted).toHaveLength(2);
    // Another change drops the undone one for good.
    steps = recordSteps(syncSteps(steps, history(["a", "c"])), [cleaning({ removeDuplicates: true }, ["impute"])], history(["a", "c"]));
    expect(steps).toHaveLength(2);
    expect(taskCleaning(steps)).toMatchObject({ accepted: [{ change: "trim" }, { change: "duplicates" }], declined: ["impute"] });
  });

  it("una versión retirada por los límites sigue en los datos", () => {
    const steps = recordSteps([], [cleaning({ trimText: true })], history(["a"]));
    expect(taskCleaning(syncSteps(steps, history(["b", "c"])))?.accepted).toHaveLength(1);
  });

  it("sabe si la receta fue antes que la limpieza", () => {
    const both = recordSteps([], [cleaning({ trimText: true }), { kind: "recipe" }], history(["a", "b"]));
    expect(both.map((step) => step.entryId)).toEqual(["a", "b"]);
    expect(taskCleaning(both)?.recipeFirst).toBe(false);
    expect(recipeWasApplied(both)).toBe(true);
    expect(recipeWasApplied(syncSteps(both, history(["a", "b"], 1)))).toBe(false);
    const first = recordSteps(recordSteps([], [{ kind: "recipe" }], history(["a"])), [cleaning({ trimText: true })], history(["a", "b"]));
    expect(taskCleaning(first)?.recipeFirst).toBe(true);
  });

  it("nombra los cambios que no puede repetir, también sin historial o al reabrir un proyecto", () => {
    const steps = recordSteps([], [{ kind: "other", label: "Se quitó 1 columna" }], history(["a"]));
    expect(unrepeatedChanges(steps, history(["a"]))).toEqual(["Cambio a"]);
    expect(unrepeatedChanges(syncSteps(steps, history(["a"], 0)), history(["a"], 0))).toEqual([]);
    expect(unrepeatedChanges([], history(["x"]))).toEqual(["Cambio x"]);
    const without: AppliedStep[] = recordSteps([], [{ kind: "other", label: "Se quitó 1 columna" }], EMPTY_HISTORY);
    expect(unrepeatedChanges(without, EMPTY_HISTORY)).toEqual(["Se quitó 1 columna"]);
    expect(unrepeatedChanges(recordSteps([], [cleaning({ trimText: true })], history(["a"])), history(["a"]))).toEqual([]);
  });

  it("reutiliza el orden de las fechas solo si vale para todas las dudosas", () => {
    const dates = (names: string[]): ProposalItem[] => [{
      id: "dates", title: "", hint: "", examples: [],
      dateColumns: names.map((name) => ({ name, order: null, sample: "01/02/2026" })),
    }];
    const saved = {
      accepted: [{ change: "dates" as const, columns: ["alta", "baja"] }], declined: [], normalizeColumnNames: false, recipeFirst: false,
      dateOrders: [{ column: "alta", order: "dmy" as const }, { column: "baja", order: "mdy" as const }],
    };
    expect(savedDateOrder(dates(["alta"]), saved)).toBe("dmy");
    expect(savedProposalSelection(dates(["alta"]), saved).dates).toBe(true);
    for (const names of [["alta", "baja"], ["alta", "nueva"]]) {
      expect(savedDateOrder(dates(names), saved)).toBeNull();
      expect(savedProposalSelection(dates(names), saved).dates).toBe(false);
    }
  });

  it("comprueba la receta por lo que necesita, no por el tipo exacto, y cuenta los nombres por normalizar", () => {
    const recipe = {
      renames: [], casts: [], dateParses: [], filters: [{ column: "total", operator: "gt" as const, value: "1" }],
      calculatedColumn: null, findReplace: null, keepColumns: null, splitColumn: null, mergeColumns: null,
      outlierTreatments: [], groupSummary: null, contactNormalizations: [], textExtractions: [],
    };
    const dataset = (columns: { name: string; dataType: string }[]) => ({ fileName: "a.csv", fileSizeBytes: 1, rowCount: 1, columnCount: columns.length, columns, rows: [] });
    expect(recipeMismatch(recipe, dataset([{ name: "total", dataType: "Int64" }]))).toBeNull();
    expect(recipeMismatch(recipe, dataset([{ name: "total", dataType: "String" }]))).toBe("la columna «total» tiene otro tipo de dato");
    expect(recipeMismatch(recipe, dataset([{ name: "otra", dataType: "Int64" }]))).toBe("falta la columna «total»");
    const names = ["fecha_venta", "Fecha Venta", "año", "2024", "total"].map((name) => ({ name, dataType: "String" }));
    expect(columnsToRename(names)).toBe(3);
  });
});
