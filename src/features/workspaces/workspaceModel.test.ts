import { describe, expect, it } from "vitest";

import { openingPhase, phaseLabels, stepForPhase, workflowSteps } from "./workspaceModel";

describe("modelo del flujo", () => {
  it("tiene tres pasos: Cargar, Limpiar y Entregar", () => {
    expect(workflowSteps.map(({ label }) => label)).toEqual(["Cargar", "Limpiar", "Entregar"]);
  });

  it("nombra las cinco pantallas y sitúa cada una en un paso", () => {
    const phases = Object.keys(phaseLabels) as (keyof typeof phaseLabels)[];
    expect(phases.map(stepForPhase)).toEqual(["load", "prepare", "prepare", "prepare", "deliver"]);
  });

  it("abre en Limpiar los proyectos guardados en Revisar o sin etapa", () => {
    expect(openingPhase("review")).toBe("prepare");
    expect(openingPhase(undefined)).toBe("prepare");
    expect(openingPhase("explore")).toBe("explore");
    expect(openingPhase("deliver")).toBe("deliver");
  });
});
