// What the person did in Limpiar, tied to the history: undoing a change takes
// it out, redoing it puts it back. A reusable task repeats what is left.
import type {
  AppliedStep,
  AppliedStepKind,
  CleaningChange,
  CleaningDecision,
  HistoryState,
  SafeCorrectionOptions,
  TaskCleaning,
} from "../../bridge";
import { ORIGIN_LABEL } from "./prepareModel";

/** The name the engine gives a recipe in the history; a task takes it with its own. */
const RECIPE_LABEL = "Aplicar receta de transformación";

/** The decisions behind the options sent to the engine: columns, never the values to replace. */
export function cleaningDecision(options: SafeCorrectionOptions, declined: CleaningChange[]): CleaningDecision {
  const accepted: CleaningDecision["accepted"] = [];
  const accept = (change: CleaningChange, applied: boolean | undefined, columns: string[] = []) => {
    if (applied) accepted.push({ change, columns });
  };
  const listed = (change: CleaningChange, columns: string[] | undefined) => accept(change, (columns?.length ?? 0) > 0, columns);
  accept("sentinels", options.normalizeSentinels);
  accept("trim", options.trimText);
  listed("variants", options.mergeValues?.map((merge) => merge.column));
  listed("types", options.castColumns);
  listed("textNumbers", options.nullifyColumns);
  listed("dates", options.dateColumns?.map((date) => date.column));
  accept("duplicates", options.removeDuplicates);
  accept("impute", options.imputeMissing, options.imputeColumns);
  if (options.lineAmount) accept("amount", true, [options.lineAmount.quantity, options.lineAmount.price]);
  return {
    accepted,
    declined,
    dateOrders: options.dateColumns ?? [],
    normalizeColumnNames: options.normalizeColumnNames,
  };
}

/**
 * Marks what the history has undone. A step that is no longer listed was
 * dropped with the redo branch if it was undone; otherwise its version was
 * retired by the limits and the change is still in the data.
 */
export function syncSteps(steps: AppliedStep[], history: HistoryState): AppliedStep[] {
  return steps.flatMap((step) => {
    const entry = step.entryId === null ? undefined : history.entries.find((candidate) => candidate.id === step.entryId);
    if (!entry) return step.undone ? [] : [step];
    const undone = entry.index > history.currentIndex;
    return [undone === step.undone ? step : { ...step, undone }];
  });
}

/** Adds the steps that produced the last versions of the history, in order. */
export function recordSteps(steps: AppliedStep[], added: AppliedStepKind[], history: HistoryState): AppliedStep[] {
  const known = new Set(steps.map((step) => step.entryId));
  return [
    ...steps,
    ...added.map((step, position) => {
      const index = history.currentIndex - (added.length - 1 - position);
      const id = history.entries.find((entry) => entry.index === index && index > 0)?.id ?? null;
      return { ...step, entryId: known.has(id) ? null : id, undone: false };
    }),
  ];
}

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

export function recipeWasApplied(steps: AppliedStep[]): boolean {
  return steps.some((step) => step.kind === "recipe" && !step.undone);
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
