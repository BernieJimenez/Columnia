// What a task saved now would repeat of the changes made in Limpiar, and what
// it would not. Only the panel of tasks needs it, so it loads with the panel.
import type { AppliedStep, CleaningChange, HistoryState, TaskCleaning } from "../../bridge";
import { ORIGIN_LABEL } from "../prepare/prepareModel";

/** The name the engine gives a recipe in the history; a task takes it with its own. */
const RECIPE_LABEL = "Aplicar receta de transformación";

/** Every decision still in the data, as a task keeps it; null when there is none. */
export function taskCleaning(steps: AppliedStep[]): TaskCleaning | null {
  const done = steps.filter((step) => !step.undone);
  const decisions = done.flatMap((step) => (step.kind === "cleaning" ? [step.decision] : []));
  if (decisions.length === 0) return null;
  const accepted = new Map<CleaningChange, Set<string>>();
  const orders = new Map<string, TaskCleaning["dateOrders"][number]>();
  for (const decision of decisions) {
    for (const { change, columns } of decision.accepted) {
      accepted.set(change, new Set([...(accepted.get(change) ?? []), ...columns]));
    }
    for (const plan of decision.dateOrders) orders.set(plan.column, plan);
  }
  return {
    accepted: [...accepted].map(([change, columns]) => ({ change, columns: [...columns] })),
    declined: [...new Set(decisions.flatMap((decision) => decision.declined))].filter((change) => !accepted.has(change)),
    dateOrders: [...orders.values()],
    normalizeColumnNames: decisions.some((decision) => decision.normalizeColumnNames),
    recipeFirst: done.find((step) => step.kind !== "other")?.kind === "recipe",
  };
}

/**
 * The changes in the data that a task cannot repeat, by the name the history
 * gives them: also those of a project saved before it kept its steps.
 */
export function unrepeatedChanges(steps: AppliedStep[], history: HistoryState): string[] {
  const repeated = new Set(steps.flatMap((step) => (step.kind === "other" ? [] : [step.entryId])));
  const listed = history.entries.filter((entry) => entry.index > 0 && entry.index <= history.currentIndex);
  const listedIds = new Set(listed.map((entry) => entry.id));
  const names = [
    ...steps.flatMap((step) => (
      step.kind === "other" && !step.undone && (step.entryId === null || !listedIds.has(step.entryId)) ? [step.label] : []
    )),
    ...listed.filter((entry) => entry.label !== ORIGIN_LABEL && entry.label !== RECIPE_LABEL && !repeated.has(entry.id)).map((entry) => entry.label),
  ];
  return [...new Set(names)];
}
