// What the person did in Limpiar, tied to the history: undoing a change takes
// it out, redoing it puts it back. A reusable task repeats what is left.
import type { AppliedStep, AppliedStepKind, HistoryState } from "../../bridge";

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

export function recipeWasApplied(steps: AppliedStep[]): boolean {
  return steps.some((step) => step.kind === "recipe" && !step.undone);
}
