import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { DatasetPreview, DatasetProfile } from "../../bridge";
import { createReadyDatasetStatus } from "../load/loadModel";
import { ReviewPhase } from "./ReviewPhase";

const dataset: DatasetPreview = {
  fileName: "calidad.csv",
  fileSizeBytes: 64,
  rowCount: 4,
  columnCount: 1,
  columns: [{ name: "monto", dataType: "String" }],
  rows: [["10"], [null], ["30"], ["40"]],
};

const profile: DatasetProfile = {
  rowCount: 4,
  duplicateRowCount: 0,
  nearDuplicateRowCount: 0,
  duplicatePercentage: 0,
  columns: [{
    name: "monto",
    dataType: "String",
    nullCount: 1,
    completenessPercentage: 75,
    uniqueCount: 3,
    minimum: "10",
    maximum: "40",
    mean: null,
    emptyCount: 0,
    minimumLength: 2,
    maximumLength: 2,
    averageLength: 2,
    suggestedType: "integer",
    typeMatchPercentage: 75,
    invalidTypeCount: 1,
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
  }],
};

describe("ReviewPhase design", () => {
  it("enseña el análisis directamente, sin correcciones ni acciones que ya viven en Limpiar", () => {
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={{
          status: { kind: "idle" },
          keyColumns: [],
          onKeyColumnsChange: () => undefined,
          onCompare: () => undefined,
          onClear: () => undefined,
          onConsolidate: () => undefined,
          onResolveConflicts: () => undefined,
          onConflictPageChange: () => undefined,
          joinStatus: { kind: "idle" },
          joinType: "inner",
          onJoinTypeChange: () => undefined,
          onJoin: () => undefined,
        }}
      />,
    );

    expect(screen.getByRole("heading", { level: 2, name: "Datos y análisis" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Completitud global" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Perfil por columna" })).toBeVisible();
    expect(screen.getByRole("heading", { name: "Configuración del análisis" })).toBeVisible();
    expect(screen.queryByText(/por corregir|cosas? que decides tú/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Ver cambios propuestos|Ver nulos/ })).not.toBeInTheDocument();
    expect(screen.getByText("Comparar con otro archivo", { selector: "summary span" }).closest("details")).not.toHaveAttribute("open");
  });
});
