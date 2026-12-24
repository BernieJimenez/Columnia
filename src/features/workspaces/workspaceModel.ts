import type { ProjectActivePhase } from "../../bridge/project-contracts";

/**
 * Every screen the app can show. Saved projects keep these ids, so a screen
 * that stops being a step (Revisar, Explorar) stays here as a view.
 */
export type WorkflowPhase = ProjectActivePhase;

/** The three steps of the flow, in order. */
export const workflowSteps = [
  { id: "load", label: "Cargar", description: "Elegir los datos" },
  { id: "prepare", label: "Limpiar", description: "Corregir lo que haga falta" },
  { id: "deliver", label: "Entregar", description: "Guardar una copia" },
] as const satisfies readonly { id: WorkflowPhase; label: string; description: string }[];

type WorkflowStep = (typeof workflowSteps)[number]["id"];

export const phaseLabels: Record<WorkflowPhase, string> = {
  load: "Cargar",
  review: "Datos y análisis",
  prepare: "Limpiar",
  explore: "Gráficos",
  deliver: "Entregar",
};

/** The step a screen belongs to: the views opened from «Más» are part of Limpiar. */
export function stepForPhase(phase: WorkflowPhase): WorkflowStep {
  return phase === "review" || phase === "explore" ? "prepare" : phase;
}

/** Where a saved project opens: Revisar was a step and is now part of Limpiar. */
export function openingPhase(phase: WorkflowPhase | undefined): WorkflowPhase {
  return phase === undefined || phase === "review" ? "prepare" : phase;
}
