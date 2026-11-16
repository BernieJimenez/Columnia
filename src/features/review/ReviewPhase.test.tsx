import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { localeText } from "../../test/localeText";

import type {
  DatasetPreview,
  DatasetProfile,
  DatasetQueryResult,
  TemporalAggregationSeries,
} from "../../bridge";
import * as bridge from "../../bridge";
import { useState } from "react";
import { buildPrepareProposal } from "../prepare/proposalModel";
import type { DatasetQueryEngine, SqlQueryHistoryEntry } from "../../bridge";
import { DatasetPreviewPanel, LocalQueryPanel, ReviewPhase, sqlIdentifier, type SqlQueryDraft } from "./ReviewPhase";
import { formatNumber } from "../../format";
import { formatStatistic, readsAsCode } from "./ReviewCharts";
import { createReadyDatasetStatus } from "../load/loadModel";
import type { QualityActionTarget } from "./qualityActionPlan";
import { beginProfileAnalysis, type ProfileStatus } from "./reviewModel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const NO_HISTORY: SqlQueryHistoryEntry[] = [];

/**
 * The SQL query lives in the top bar's console, not in Revisar: this harness
 * mounts the same panel the way App does (the draft is kept by the owner, and
 * the panel is gone while the preview tab is shown).
 */
function SqlPanelHarness({
  datasetStatus,
  datasetRevision = 0,
  reviewTab = "diagnosis",
  comparison,
  sqlHistory = NO_HISTORY,
  onSqlHistoryChange = () => undefined,
  queryEngine,
  onQueryEngineChange = () => undefined,
}: Partial<Parameters<typeof ReviewPhase>[0]> & {
  datasetStatus: Parameters<typeof ReviewPhase>[0]["datasetStatus"];
  sqlHistory?: SqlQueryHistoryEntry[];
  onSqlHistoryChange?: (entries: SqlQueryHistoryEntry[]) => void;
  queryEngine?: DatasetQueryEngine;
  onQueryEngineChange?: (engine: DatasetQueryEngine) => void;
}) {
  const [draft, setDraft] = useState<SqlQueryDraft | null>(null);
  if (reviewTab === "preview") return null;
  return (
    <LocalQueryPanel
      columnNames={datasetStatus.dataset.columns.map((column) => column.name)}
      comparisonAvailable={comparison?.status.kind === "ready"}
      queryHistory={sqlHistory}
      onQueryHistoryChange={onSqlHistoryChange}
      draft={draft}
      onDraftChange={setDraft}
      queryEngine={queryEngine}
      onQueryEngineChange={onQueryEngineChange}
      datasetRevision={datasetRevision}
    />
  );
}

const dataset: DatasetPreview = {
  fileName: "datos.csv",
  fileSizeBytes: 100,
  rowCount: 120,
  columnCount: 2,
  columns: [
    { name: "id", dataType: "String" },
    { name: "nota", dataType: "String" },
  ],
  rows: [["51", null], ["52", "ok"]],
};

const profile: DatasetProfile = {
  rowCount: 120,
  duplicateRowCount: 3,
  nearDuplicateRowCount: 0,
  duplicatePercentage: 2.5,
  numericCorrelations: {
    columns: ["id", "nombre"],
    pairs: [
      { firstColumn: "id", secondColumn: "nombre", coefficient: -0.42, sampleCount: 114 },
    ],
    sampledRowCount: 120,
    truncated: false,
  },
  categoricalGroupSummaries: [
    {
      column: "estado",
      distinctCount: 3,
      truncated: true,
      groups: [
        { label: "Activo", rowCount: 72, percentage: 60, isOther: false },
        { label: "Resto", rowCount: 48, percentage: 40, isOther: true },
      ],
    },
  ],
  columns: [
    {
      name: "id",
      dataType: "Int64",
      nullCount: 0,
      completenessPercentage: 100,
      uniqueCount: 120,
      minimum: "1",
      maximum: "120",
      mean: 60.5,
      emptyCount: null,
      minimumLength: null,
      maximumLength: null,
      averageLength: null,
      suggestedType: null,
      typeMatchPercentage: null,
      invalidTypeCount: null,
      sentinelCount: null,
      encodingIssueCount: null,
      privacySignal: null,
      standardDeviation: 34.6,
      firstQuartile: 30,
      median: 60,
      thirdQuartile: 90,
      outlierCount: 2,
      histogram: [
        { lower: 1, upper: 30.75, count: 20 },
        { lower: 30.75, upper: 60.5, count: 35 },
        { lower: 60.5, upper: 90.25, count: 40 },
        { lower: 90.25, upper: 120, count: 25 },
      ],
      dateOrder: null,
      dateHasTime: null,
      untrimmedCount: null,
    },
    {
      name: "nombre",
      dataType: "String",
      nullCount: 6,
      completenessPercentage: 95,
      uniqueCount: 110,
      minimum: "Ana",
      maximum: "Zoe",
      mean: null,
      emptyCount: 2,
      minimumLength: 3,
      maximumLength: 12,
      averageLength: 6.4,
      suggestedType: null,
      typeMatchPercentage: 95,
      invalidTypeCount: 6,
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
    },
  ],
};

const temporalProfile: DatasetProfile = {
  ...profile,
  temporalSeries: [
    {
      column: "fecha",
      granularity: "month",
      parsedRowCount: 108,
      unparsedRowCount: 12,
      truncated: false,
      periods: [
        { period: "2024-01", rowCount: 24, percentage: 22.2 },
        { period: "2024-02", rowCount: 36, percentage: 33.3 },
        { period: "2024-03", rowCount: 48, percentage: 44.4 },
      ],
    },
  ],
  columns: [
    ...profile.columns,
    {
      ...profile.columns[0],
      name: "fecha",
      dataType: "Date",
      nullCount: 12,
      completenessPercentage: 90,
      uniqueCount: 100,
      minimum: "2024-01-01",
      maximum: "2024-12-31",
      mean: null,
      emptyCount: null,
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
    },
    {
      ...profile.columns[0],
      name: "actualizado_en",
      dataType: "Datetime(time_unit='ms', time_zone='UTC')",
      nullCount: 0,
      completenessPercentage: 100,
      uniqueCount: 120,
      minimum: "2024-01-01T08:00:00+00:00",
      maximum: "2024-12-31T18:30:00+00:00",
      mean: null,
      emptyCount: null,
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
    },
  ],
};

const dailyTemporalProfile: DatasetProfile = {
  ...temporalProfile,
  temporalSeries: [
    {
      column: "fecha",
      granularity: "day",
      parsedRowCount: 4,
      unparsedRowCount: 0,
      truncated: false,
      periods: [
        { period: "2024-04-01", rowCount: 1, percentage: 25 },
        { period: "2024-04-02", rowCount: 0, percentage: 0 },
        { period: "2024-04-03", rowCount: 2, percentage: 50 },
        { period: "2024-04-04", rowCount: 0, percentage: 0 },
        { period: "2024-04-05", rowCount: 1, percentage: 25 },
      ],
    },
  ],
};

const emptyDailyTemporalProfile: DatasetProfile = {
  ...dailyTemporalProfile,
  temporalSeries: [
    {
      ...dailyTemporalProfile.temporalSeries![0],
      parsedRowCount: 0,
      unparsedRowCount: 120,
      periods: [],
    },
  ],
};

const inferredTemporalProfile: DatasetProfile = {
  ...temporalProfile,
  columns: temporalProfile.columns.map((column) =>
    column.name === "fecha"
      ? {
          ...column,
          dataType: "str",
          minimum: "2024-01-15",
          maximum: "2024-03-28",
          suggestedType: "date",
          typeMatchPercentage: 100,
          invalidTypeCount: 0,
        }
      : column,
  ),
};

const numericTemporalProfile: DatasetProfile = {
  ...temporalProfile,
  columns: [
    ...temporalProfile.columns,
    {
      ...profile.columns[0],
      name: "ventas",
      nullCount: 5,
      completenessPercentage: 95,
      uniqueCount: 90,
      minimum: "0",
      maximum: "1000",
      mean: 420,
      outlierCount: 0,
    },
  ],
};

const multipleTemporalProfile: DatasetProfile = {
  ...numericTemporalProfile,
  temporalSeries: [
    ...numericTemporalProfile.temporalSeries!,
    {
      ...numericTemporalProfile.temporalSeries![0],
      column: "fecha_entrega",
    },
  ],
  columns: [
    ...numericTemporalProfile.columns,
    {
      ...numericTemporalProfile.columns.find((column) => column.name === "fecha")!,
      name: "fecha_entrega",
    },
  ],
};

const temporalMeanSeries: TemporalAggregationSeries = {
  dateColumn: "fecha",
  valueColumn: "ventas",
  aggregation: "mean",
  granularity: "month",
  parsedRowCount: 108,
  unparsedRowCount: 12,
  truncated: false,
  periods: [
    { period: "2024-01", rowCount: 24, valueCount: 3, value: 25 },
    { period: "2024-02", rowCount: 36, valueCount: 0, value: null },
    { period: "2024-03", rowCount: 48, valueCount: 2, value: 40 },
  ],
};

function temporalTrendElement(
  profileForTest: DatasetProfile = numericTemporalProfile,
  datasetRevision = 17,
  onContinueToPrepare?: (target?: QualityActionTarget) => void,
) {
  return (
    <ReviewPhase
      datasetStatus={createReadyDatasetStatus(dataset)}
      profileStatus={{ kind: "ready", profile: profileForTest }}
      reviewTab="diagnosis"
      onTabChange={() => undefined}
      onPageChange={() => undefined}
      onCancelProfile={() => undefined}
      onContinueToPrepare={onContinueToPrepare}
      datasetRevision={datasetRevision}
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
    />
  );
}

function renderTemporalTrend(
  profileForTest: DatasetProfile = numericTemporalProfile,
  datasetRevision = 17,
) {
  return render(temporalTrendElement(profileForTest, datasetRevision));
}

describe("formatStatistic", () => {
  it("no muestra 0 para magnitudes pequeñas (FUN-28)", () => {
    expect(formatStatistic(0.0001)).not.toBe("0");
    expect(formatStatistic(0.0001)).toBe((0.0001).toLocaleString("es-ES", { maximumSignificantDigits: 3 }));
    expect(formatStatistic(-0.00025)).toBe((-0.00025).toLocaleString("es-ES", { maximumSignificantDigits: 3 }));
    expect(formatStatistic(0)).toBe("0");
    expect(formatStatistic(12.34567)).toBe((12.346).toLocaleString("es-ES"));
    expect(formatStatistic(null)).toBe("—");
  });

  it("escribe años y códigos sin separador de millares (TXT-06)", () => {
    expect(readsAsCode("release_year", 1925, 2021)).toBe(true);
    expect(readsAsCode("cliente_id", 1001, 98_004)).toBe(true);
    expect(readsAsCode("importe", 1001, 98_004)).toBe(false);
    expect(readsAsCode("precio", 1000.5, 2000)).toBe(false);
    expect(formatStatistic(1925, false)).toBe("1925");
  });

  it("un año con límites no enteros sigue sin separador y no hay «-0» (UX-08)", () => {
    expect(readsAsCode("release_year", 1925.5, 2013.25)).toBe(true);
    expect(formatStatistic(-0)).toBe("0");
    expect(formatNumber(-1.5e-15, 3)).toBe("0");
    expect(formatNumber(2013.4, 3, false)).toBe((2013.4).toLocaleString("es-ES", { useGrouping: false }));
  });

  it("la tabla de perfil y la de estadísticas escriben el año como «2013» (UX-08)", () => {
    const years = {
      ...profile,
      columns: [{
        ...profile.columns[0]!,
        name: "release_year",
        dataType: "i64",
        minimum: "1925",
        maximum: "2021",
        mean: 2013.4,
        firstQuartile: 2013,
        median: 2017,
        thirdQuartile: 2019,
        standardDeviation: 8.5,
      }],
    };
    render(temporalTrendElement(years, 17, vi.fn()));
    const grouped = (2013).toLocaleString("es-ES");
    for (const table of screen.getAllByRole("table")) {
      if (grouped !== "2013") expect(table).not.toHaveTextContent(grouped);
    }
    expect(screen.getAllByRole("cell", { name: "2017" }).length).toBeGreaterThan(0);
  });
});

const baseComparison = {
  status: { kind: "idle" as const },
  keyColumns: [],
  onKeyColumnsChange: () => undefined,
  onCompare: () => undefined,
  onClear: () => undefined,
  onConsolidate: () => undefined,
  onResolveConflicts: () => undefined,
  onConflictPageChange: () => undefined,
  joinStatus: { kind: "idle" as const },
  joinType: "inner" as const,
  onJoinTypeChange: () => undefined,
  onJoin: () => undefined,
};

describe("ReviewPhase", () => {
  it("una sola lista arriba y un bloque «No se corrige solo» con la acción de cada elemento", () => {
    const onContinueToPrepare = vi.fn();
    render(temporalTrendElement(profile, 17, onContinueToPrepare));

    expect(screen.queryByRole("list", { name: "Prioridades de revisión" })).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Vista rápida de calidad")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "No se corrige solo" })).toBeInTheDocument();
    const block = screen.getByRole("list", { name: "Lo que no se corrige solo" });
    expect(block).toHaveTextContent("6 nulos en 1 columna");
    expect(block).toHaveTextContent("6 valores incompatibles con el tipo sugerido en 1 columna");
    expect(block).toHaveTextContent("puede ser válido");
    expect(block).not.toHaveTextContent(/sin valor|sin dato/);
    fireEvent.click(within(block).getByRole("button", { name: "Ver nulos en Preparar" }));
    expect(onContinueToPrepare).toHaveBeenLastCalledWith("missingValues");
    fireEvent.click(within(block).getByRole("button", { name: "Ver incompatibles en Preparar" }));
    expect(onContinueToPrepare).toHaveBeenLastCalledWith("incompatibleTypes");
    fireEvent.click(screen.getByRole("button", { name: "Ver cambios propuestos" }));
    expect(onContinueToPrepare).toHaveBeenLastCalledWith();
  });

  it("la columna de auditoría _cambios no cuenta en el resumen ni aparece en el perfil (FUN-49)", () => {
    const withAudit = {
      ...profile,
      columns: [...profile.columns, { ...profile.columns[0], name: "_cambios", nullCount: 100, completenessPercentage: 16.7 }],
    };
    render(temporalTrendElement(withAudit, 17, vi.fn()));
    expect(screen.getByRole("list", { name: "Lo que no se corrige solo" })).toHaveTextContent("6 nulos en 1 columna");
    expect(screen.queryByRole("cell", { name: "_cambios" })).not.toBeInTheDocument();
  });

  it("sugiere la convención de coma decimal para varias columnas (PROD-04)", () => {
    const commaProfile = {
      ...profile,
      columns: profile.columns.map((column, index) =>
        index < 2 ? { ...column, nullCount: 0, emptyCount: 0, commaDecimalCount: profile.rowCount } : column,
      ),
    };
    const onReturnToLoad = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile: commaProfile }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        onReturnToLoad={onReturnToLoad}
        comparison={baseComparison}
      />,
    );
    const block = screen.getByRole("list", { name: "Lo que no se corrige solo" });
    expect(block).toHaveTextContent(
      `${(profile.rowCount * 2).toLocaleString("es-ES")} celdas con coma decimal leídas como texto en «${profile.columns[0].name}», «${profile.columns[1].name}»`,
    );
    expect(block).toHaveTextContent("«Decimal coma · miles punto»");
    fireEvent.click(within(block).getByRole("button", { name: "Volver a cargar con coma decimal" }));
    expect(onReturnToLoad).toHaveBeenCalledOnce();
  });

  it("avisa de que las cifras son de la versión actual tras cambiar los datos en Preparar", () => {
    const element = (currentChange?: string) => (
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        onReturnToLoad={() => undefined}
        comparison={baseComparison}
        currentChange={currentChange}
      />
    );
    const { rerender } = render(element());
    expect(screen.queryByText(/Los datos cambiaron en Preparar/)).not.toBeInTheDocument();
    rerender(element("Rellenar nulos de cpu_usage"));
    expect(screen.getByText(/Los datos cambiaron en Preparar/)).toHaveTextContent(
      "Los datos cambiaron en Preparar: estas cifras son de la versión actual («Rellenar nulos de cpu_usage»), no del archivo que cargaste.",
    );
    // Informative, not a warning: neutral style without the amber side accent.
    expect(screen.getByRole("note")).toHaveClass("notice--info");
  });

  it("los datos personales y los valores no finitos entran en el bloque", () => {
    const personalProfile = {
      ...profile,
      columns: profile.columns.map((column, index) =>
        index === 0 ? { ...column, privacySignal: "email" as const, nonFiniteCount: 2 } : column,
      ),
    };
    render(temporalTrendElement(personalProfile, 17, vi.fn()));
    const block = screen.getByRole("list", { name: "Lo que no se corrige solo" });
    expect(block).toHaveTextContent(`1 columna con datos personales: «${profile.columns[0].name}»`);
    expect(block).toHaveTextContent(`2 valores no finitos (NaN o infinito) en «${profile.columns[0].name}»`);
  });

  it("sin nada que quede fuera de la propuesta no hay bloque", () => {
    const clean = {
      ...profile,
      columns: profile.columns.map((column) => ({ ...column, nullCount: 0, invalidTypeCount: 0 })),
    };
    render(temporalTrendElement(clean, 17, vi.fn()));
    expect(screen.queryByRole("heading", { name: "No se corrige solo" })).not.toBeInTheDocument();
  });

  it("el error del perfil lleva dentro «Reintentar análisis», una causa probable y el foco", () => {
    const onRetryProfile = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "error", message: "fallo de lectura" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        onRetryProfile={onRetryProfile}
        comparison={baseComparison}
      />,
    );
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("No se pudo analizar la calidad: fallo de lectura");
    expect(alert).toHaveTextContent("Causa probable");
    expect(alert).toHaveFocus();
    fireEvent.click(within(alert).getByRole("button", { name: "Reintentar análisis" }));
    expect(onRetryProfile).toHaveBeenCalledOnce();
  });

  it("el análisis cancelado lleva dentro «Reintentar análisis», sin mandar al pie", () => {
    const onRetryProfile = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "cancelled" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        onRetryProfile={onRetryProfile}
        comparison={baseComparison}
      />,
    );
    const notice = screen.getByRole("status");
    expect(notice).toHaveTextContent("El análisis se canceló");
    expect(notice).not.toHaveTextContent(/abajo|acción principal/);
    fireEvent.click(within(notice).getByRole("button", { name: "Reintentar análisis" }));
    expect(onRetryProfile).toHaveBeenCalledOnce();
  });

  it("«Más análisis y herramientas» tiene un solo nivel: secciones con encabezado, sin plegables anidados ni la consulta SQL", () => {
    render(temporalTrendElement(profile, 17, () => undefined));

    const more = screen.getByText("Más análisis y herramientas").closest("details") as HTMLElement;
    // Nothing inside is a disclosure that structures the page; only the «Ver datos exactos» alternates remain.
    const nested = [...more.querySelectorAll("details")].filter((details) => !details.classList.contains("quality-data-details"));
    expect(nested).toEqual([]);
    for (const name of ["Completitud global", "Señales del perfil", "Perfil por columna", "Configuración del análisis"]) {
      expect(within(more).getByRole("heading", { level: 4, name })).toBeInTheDocument();
    }
    expect(screen.queryByText("Ver análisis detallado")).not.toBeInTheDocument();
    expect(screen.queryByText("Ver perfil por columna")).not.toBeInTheDocument();
    expect(within(more).queryByRole("textbox", { name: "Consulta SQL" })).not.toBeInTheDocument();
    expect(within(more).queryByText("Filas analizadas")).not.toBeInTheDocument();
    // The exact-data tables stay as helpers of one table, closed.
    for (const details of more.querySelectorAll("details.quality-data-details")) expect(details).not.toHaveAttribute("open");
  });

  it("«Completitud por columna» solo dibuja las columnas incompletas y resume las demás en una línea", () => {
    render(temporalTrendElement(profile, 17, () => undefined));
    const group = screen.getByRole("group", { name: "Completitud por columna" });
    const items = within(screen.getByRole("list", { name: "Completitud por columna" })).getAllByRole("listitem");
    const incomplete = profile.columns.filter((column) => column.completenessPercentage < 100).length;
    expect(items).toHaveLength(incomplete);
    expect(group).toHaveTextContent(new RegExp(`Se omiten ${profile.columns.length - incomplete} columnas? completas?`));
    // The «Más análisis» section is not a box inside the disclosure.
    expect(screen.getByRole("heading", { name: "Señales del perfil" }).closest("section")).toHaveClass("quality-visuals");
  });

  it("«Cobertura temporal» dice «No disponible» una vez cuando no hay rango", () => {
    const withoutRange: DatasetProfile = {
      ...profile,
      columns: profile.columns.map((column, index) =>
        index === 0 ? { ...column, dataType: "Date", minimum: null, maximum: null } : column),
    };
    render(temporalTrendElement(withoutRange, 18, () => undefined));
    const table = screen.getByRole("table", { name: "Tabla de cobertura temporal" });
    expect(within(table).getAllByText("No disponible")).toHaveLength(1);
    expect(table).not.toHaveTextContent(/Rango parcial/);
    expect(table).not.toHaveTextContent("→");
  });

  it("los nulos que la propuesta rellena no se cuentan otra vez en «No se corrige solo»", () => {
    const base = profile.columns.find((column) => column.name === "nombre")!;
    const filled = {
      ...base,
      name: "categoria",
      dataType: "String",
      nullCount: 4,
      sentinelCount: 0,
      suggestedType: null,
      invalidTypeCount: 0,
      uniqueCount: 3,
      averageLength: 5,
      emptyCount: 0,
    };
    const unfilled = { ...base, name: "comentario", nullCount: 9, sentinelCount: 0, suggestedType: null, invalidTypeCount: 0, uniqueCount: 100, averageLength: 80, emptyCount: 0 };
    const mixed: DatasetProfile = {
      ...profile,
      columns: [...profile.columns.filter((column) => column.name !== "nombre"), filled, unfilled],
    };
    const mixedDataset: DatasetPreview = {
      ...dataset,
      columns: [...dataset.columns, { name: "categoria", dataType: "String" }, { name: "comentario", dataType: "String" }],
      rows: dataset.rows.map((row) => [...row, "a", "b"]),
    };
    const proposal = buildPrepareProposal(mixed, mixedDataset);
    const impute = proposal.find((item) => item.id === "impute");
    expect(impute?.columns?.map((column) => column.name)).toEqual(["categoria"]);

    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(mixedDataset)}
        profileStatus={{ kind: "ready", profile: mixed }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={baseComparison}
      />,
    );
    // Above: «Rellenar 4 nulos»; below, only the 9 nulls the proposal leaves alone.
    expect(within(screen.getByLabelText("Resumen de calidad del dataset")).getByText(/Rellenar 4 nulos en 1 columna/)).toBeInTheDocument();
    const block = screen.getByRole("list", { name: "Lo que no se corrige solo" });
    expect(block).toHaveTextContent("9 nulos en 1 columna que la propuesta no rellena");
    expect(block).toHaveTextContent("Son distintos de los 4 que la propuesta ofrece rellenar");
    expect(block).not.toHaveTextContent("13 nulos");
  });

  it("marca las columnas con marcadores «sin dato» donde la completitud podría engañar", () => {
    const base = profile.columns.find((column) => column.name === "nombre")!;
    const marked: DatasetProfile = {
      ...profile,
      columns: profile.columns.map((column) =>
        column === base ? { ...column, sentinelCount: 7 } : column,
      ),
    };
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile: marked }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={baseComparison}
      />,
    );
    const completeness = screen.getByRole("list", { name: "Completitud por columna" });
    expect(completeness).toHaveTextContent("incluye 7 marcadores «sin dato»");
    expect(within(completeness).getAllByText(/marcadores? «sin dato»/)).toHaveLength(1);
    expect(screen.getByRole("list", { name: "Patrones de nulos por columna" })).toHaveTextContent("sin contar 7 marcadores «sin dato»");
    expect(screen.getByText(/Completitud global/).closest("section")).toHaveTextContent("incluye 7 marcadores «sin dato»");
    // The numeric profile does not know numeric markers (-999): one general note, not per column.
    expect(screen.getByText(/no reconoce marcadores como -999/)).toBeInTheDocument();
  });

  it("con una muestra mayor que el dataset dice que las correlaciones usan todas las filas", () => {
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        analysisSampleRows={100_000}
        comparison={baseComparison}
      />,
    );
    expect(screen.getByText(/las correlaciones usan todas las filas \(/)).toBeInTheDocument();
  });

  it("conserva tabpanel ARIA y perfil bajo demanda", () => {
    const onAnalysisSampleRowsChange = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        analysisSampleRows={50_000}
        onAnalysisSampleRowsChange={onAnalysisSampleRowsChange}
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

    expect(screen.getByRole("tabpanel", { name: "Diagnóstico" })).toHaveAttribute(
      "aria-labelledby",
      "review-diagnosis-tab",
    );
    expect(screen.queryByRole("button", { name: "Analizar calidad" })).not.toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Filas de muestra para correlaciones" })).toHaveValue("50000");
    fireEvent.change(screen.getByRole("combobox", { name: "Filas de muestra para correlaciones" }), {
      target: { value: "10000" },
    });
    expect(onAnalysisSampleRowsChange).toHaveBeenCalledWith(10_000);
  });

  it("muestra el resultado de comparar con otro archivo y lleva a Preparar para combinar", () => {
    const onCombineInPrepare = vi.fn();
    const onCompare = vi.fn();
    const onClearComparison = vi.fn();
    const onConsolidate = vi.fn();
    const onComparisonKeyColumnsChange = vi.fn();
    const onJoin = vi.fn();
    const onJoinTypeChange = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        onCombineInPrepare={onCombineInPrepare}
        comparison={{
          status: {
          kind: "ready",
          comparison: {
            currentFileName: "datos.csv",
            comparedFileName: "actualizacion.csv",
            currentRowCount: 2,
            comparedRowCount: 2,
            commonRowCount: 1,
            currentOnlyRowCount: 1,
            comparedOnlyRowCount: 1,
            sharedColumns: ["id"],
            currentOnlyColumns: [],
            comparedOnlyColumns: [],
            schemaCompatible: true,
            keyColumns: ["id"],
            matchedKeyCount: 1,
            currentOnlyKeyCount: 0,
            comparedOnlyKeyCount: 0,
            conflictingKeyCount: 0,
            duplicateKeyCount: 0,
            conflicts: [],
            conflictOffset: 0,
            conflictsTruncated: false,
            canConsolidate: true,
            options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
          },
        },
          onCompare: onCompare,
          keyColumns: ["id"],
          onKeyColumnsChange: onComparisonKeyColumnsChange,
          onClear: onClearComparison,
          onConsolidate: onConsolidate,
          onResolveConflicts: () => undefined,
          onConflictPageChange: () => undefined,
          joinStatus: { kind: "idle" },
          joinType: "inner",
          onJoinTypeChange: onJoinTypeChange,
          onJoin: onJoin,
        }}
      />,
    );

    expect(screen.getByText("actualizacion.csv")).toBeInTheDocument();
    expect(screen.getByText("Coinciden")).toBeInTheDocument();
    // Revisar only looks: joining and consolidating moved to Preparar.
    expect(screen.queryByRole("button", { name: "Consolidar filas" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Unir/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: /\(left\)/ })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Combinar en Preparar" }));
    expect(onCombineInPrepare).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Descartar comparación" }));
    expect(onClearComparison).toHaveBeenCalledOnce();
    expect(onConsolidate).not.toHaveBeenCalled();
    expect(onJoin).not.toHaveBeenCalled();
    expect(onJoinTypeChange).not.toHaveBeenCalled();
    expect(onComparisonKeyColumnsChange).not.toHaveBeenCalled();
  });

  it("cita el nombre de columna al insertarlo en la consulta (PROD-12)", () => {
    expect(sqlIdentifier("importe")).toBe("importe");
    expect(sqlIdentifier("Apellido, Nombre")).toBe('"Apellido, Nombre"');
    expect(sqlIdentifier('dice "hola"')).toBe('"dice ""hola"""');
    expect(sqlIdentifier("2024")).toBe('"2024"');
    expect(sqlIdentifier("tabla.columna")).toBe('"tabla.columna"');
  });

  it("ejecuta la consulta SQL segura y muestra el resultado accesible", async () => {
    const onSqlHistoryChange = vi.fn();
    vi.spyOn(bridge, "queryDataset").mockResolvedValue({
      engine: "duckdb",
      columns: [{ name: "id", dataType: "Int64" }],
      rowCount: 2,
      offset: 0,
      rows: [["1"]],
      truncated: true,
    });
    render(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        sqlHistory={[{ id: 9, outcome: "error", durationMs: 18, rowCount: null }]}
        onSqlHistoryChange={onSqlHistoryChange}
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

    const editor = screen.getByRole("textbox", { name: "Consulta SQL" });
    // PROD-12: a column goes in where the cursor is, quoted when it needs it.
    fireEvent.change(editor, { target: { value: "SELECT  FROM dataset LIMIT 1" } });
    (editor as HTMLTextAreaElement).setSelectionRange(7, 7);
    fireEvent.click(screen.getByRole("button", { name: "Insertar la columna nota" }));
    expect(editor).toHaveValue("SELECT nota FROM dataset LIMIT 1");
    fireEvent.change(editor, {
      target: { value: "SELECT id FROM dataset LIMIT 1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));

    // The live region announces only the count; the details are plain text next to it.
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("2 filas"));
    expect(screen.getByRole("status")).not.toHaveTextContent("calculado con");
    expect(screen.getByText(/2 filas disponibles/)).toHaveTextContent("resultado truncado por LIMIT");
    expect(screen.getByText(/2 filas disponibles/)).toHaveTextContent("calculado con DuckDB");
    expect(screen.getByRole("status")).not.toContainElement(screen.getByRole("region", { name: "Resultado de consulta SQL" }));
    expect(screen.getByRole("region", { name: "Resultado de consulta SQL" })).toHaveTextContent("id");
    expect(screen.getByRole("heading", { name: "Actividad reciente" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Completada");
    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Error");
    expect(onSqlHistoryChange).toHaveBeenCalledWith([
      expect.objectContaining({
        id: 10,
        outcome: "success",
        durationMs: expect.any(Number),
        rowCount: 2,
      }),
      { id: 9, outcome: "error", durationMs: 18, rowCount: null },
    ]);
    expect(bridge.queryDataset).toHaveBeenCalledWith("SELECT id FROM dataset LIMIT 1", "polars");
  });

  it("conserva la consulta y su resultado al cambiar de pestaña y al re-perfilar (FUN-27)", async () => {
    vi.spyOn(bridge, "queryDataset").mockResolvedValue({
      engine: "polars",
      columns: [{ name: "id", dataType: "Int64" }],
      rowCount: 1,
      offset: 0,
      rows: [["1"]],
      truncated: false,
    });
    const comparison = {
      status: { kind: "idle" as const },
      keyColumns: [],
      onKeyColumnsChange: () => undefined,
      onCompare: () => undefined,
      onClear: () => undefined,
      onConsolidate: () => undefined,
      onResolveConflicts: () => undefined,
      onConflictPageChange: () => undefined,
      joinStatus: { kind: "idle" as const },
      joinType: "inner" as const,
      onJoinTypeChange: () => undefined,
      onJoin: () => undefined,
    };
    const view = (reviewTab: "diagnosis" | "preview", profileStatus: ProfileStatus) => (
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={profileStatus}
        reviewTab={reviewTab}
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={comparison}
      />
    );
    const { rerender } = render(view("diagnosis", { kind: "idle" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Consulta SQL" }), {
      target: { value: "SELECT id FROM dataset LIMIT 1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    await screen.findByRole("region", { name: "Resultado de consulta SQL" });

    rerender(view("preview", { kind: "idle" }));
    expect(screen.queryByRole("textbox", { name: "Consulta SQL" })).not.toBeInTheDocument();
    rerender(view("diagnosis", beginProfileAnalysis()));
    expect(screen.getByRole("textbox", { name: "Consulta SQL" })).toHaveValue("SELECT id FROM dataset LIMIT 1");
    expect(screen.getByRole("region", { name: "Resultado de consulta SQL" })).toHaveTextContent("id");
  });

  it("cancela la consulta en curso si el panel se cierra (FUN-27)", () => {
    vi.spyOn(bridge, "queryDataset").mockReturnValue(new Promise(() => undefined));
    // A failed cancellation on the way out is not an error the person sees.
    const cancel = vi.spyOn(bridge, "cancelOperation").mockRejectedValue(new Error("terminada"));
    const { unmount } = render(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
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
    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    unmount();
    expect(cancel).toHaveBeenCalledWith("query");
  });

  it("permite cancelar una consulta y no pinta una respuesta tardía", async () => {
    let resolveQuery: (result: DatasetQueryResult) => void = () => undefined;
    const pendingQuery = new Promise<DatasetQueryResult>((resolve) => {
      resolveQuery = resolve;
    });
    vi.spyOn(bridge, "queryDataset").mockReturnValue(pendingQuery);
    vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);

    render(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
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

    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    expect(screen.getByRole("button", { name: "Cancelar consulta" })).toBeEnabled();

    fireEvent.click(screen.getByRole("button", { name: "Cancelar consulta" }));
    await waitFor(() => {
      expect(bridge.cancelOperation).toHaveBeenCalledWith("query");
      expect(screen.getByRole("status")).toHaveTextContent("Consulta cancelada");
    });
    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Cancelada");

    resolveQuery({
      engine: "polars",
      columns: [{ name: "id", dataType: "Int64" }],
      rowCount: 1,
      offset: 0,
      rows: [["1"]],
      truncated: false,
    });
    await Promise.resolve();
    expect(screen.queryByRole("region", { name: "Resultado de consulta SQL" })).not.toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("No se actualizó el resultado");
  });

  it("descarta el resultado de una consulta cuando cambia la revisión del dataset", async () => {
    let resolveQuery: (result: DatasetQueryResult) => void = () => undefined;
    const pendingQuery = new Promise<DatasetQueryResult>((resolve) => {
      resolveQuery = resolve;
    });
    vi.spyOn(bridge, "queryDataset").mockReturnValue(pendingQuery);
    const nextDataset = { ...dataset, fileName: "nuevo.csv", fileSizeBytes: 101 };
    const view = render(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        datasetRevision={0}
        profileStatus={{ kind: "idle" }}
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
    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    view.rerender(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(nextDataset)}
        datasetRevision={1}
        profileStatus={{ kind: "idle" }}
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
    resolveQuery({
      engine: "polars",
      columns: [{ name: "id", dataType: "Int64" }],
      rowCount: 1,
      offset: 0,
      rows: [["1"]],
      truncated: false,
    });
    await Promise.resolve();
    expect(screen.queryByRole("region", { name: "Resultado de consulta SQL" })).not.toBeInTheDocument();
  });

  it("muestra visualizaciones accesibles con valores equivalentes al perfil", () => {
    const sampledProfile: DatasetProfile = {
      ...profile,
      numericCorrelations: {
        ...profile.numericCorrelations!,
        sampledRowCount: 87,
        rowCount: 120,
        truncated: true,
      },
    };
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile: sampledProfile }}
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

    expect(screen.getByRole("heading", { name: "Señales del perfil" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Completitud por columna" })).toHaveTextContent(localeText("nombre95.0%"),
    );
    expect(screen.getByRole("list", { name: "Valores atípicos por columna" })).toHaveTextContent(
      "id2",
    );
    expect(screen.getByRole("list", { name: "Patrones de nulos por columna" })).toHaveTextContent(
      "nombre6 nulos",
    );
    expect(screen.getByRole("table", { name: "Tabla de patrones de nulos" })).toHaveTextContent(localeText("5.0%"),
    );
    expect(screen.getByRole("list", { name: "Validación de formato por columna" })).toHaveTextContent(localeText("nombre95.0%"),
    );
    expect(screen.getByRole("table", { name: "Tabla de validación de formato" })).toHaveTextContent(
      "6",
    );
    expect(screen.getByText(/de las celdas tienen valor/)).toHaveTextContent("240 celdas");
    expect(screen.getByRole("heading", { name: "Distribución numérica" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Distribución numérica por columna" })).toHaveTextContent(
      "Q1 30 · Mediana 60 · Q3 90",
    );
    expect(screen.getByRole("heading", { name: "Histograma numérico" })).toBeInTheDocument();
    // ACC-09: every scrollable «Ver datos exactos» table is reachable by keyboard.
    const dataRegions = screen.getAllByRole("region", { name: "Ver datos exactos" });
    expect(dataRegions.length).toBeGreaterThan(0);
    for (const region of dataRegions) expect(region).toHaveAttribute("tabindex", "0");
    expect(screen.getByRole("table", { name: "Tabla de frecuencias para id" })).toHaveTextContent(
      "20",
    );
    expect(screen.getByRole("heading", { name: "Distribución por categoría" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Distribución de grupos para estado" })).toHaveTextContent(
      "Activo72 filas",
    );
    expect(screen.getByRole("table", { name: "Resumen de grupos para estado" })).toHaveTextContent(
      "Resto",
    );
    expect(screen.getByRole("heading", { name: "Correlaciones numéricas" })).toBeInTheDocument();
    expect(screen.getByText(/Pearson entre pares disponibles/)).toHaveTextContent(
      "La lectura usa una muestra de 87 de 120 filas repartida por todo el archivo y muestra las primeras 12 columnas numéricas.",
    );
    expect(
      screen.getByRole("region", { name: "Matriz de correlaciones numéricas" }),
    ).toHaveTextContent(localeText("-0.42"));
    expect(screen.getByText(/el resto está agrupado para evitar ruido y preservar privacidad/i))
      .toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Perfil de calidad por columna" })).toHaveTextContent(localeText("95.0%"),
    );
  });

  it("muestra rango y cobertura temporal sin exponer celdas", () => {
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{
          kind: "ready",
          profile: {
            ...inferredTemporalProfile,
            temporalSeries: inferredTemporalProfile.temporalSeries?.map((summary) => ({
              ...summary,
              truncated: true,
            })),
          },
        }}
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

    expect(screen.getByRole("heading", { name: "Cobertura temporal" })).toBeInTheDocument();
    const table = screen.getByRole("table", { name: "Tabla de cobertura temporal" });
    expect(table).toHaveTextContent("fecha");
    expect(table).toHaveTextContent("Fecha detectada");
    expect(table).toHaveTextContent("2024-01-15");
    expect(table).toHaveTextContent("2024-03-28");
    expect(table).toHaveTextContent("108 de 120");
    expect(table).toHaveTextContent(localeText("90.0%"));
    expect(table).toHaveTextContent("actualizado_en");
    expect(table).toHaveTextContent("Fecha y hora");
    expect(table).toHaveTextContent("2024-12-31 18:30:00 UTC");
    expect(screen.getByRole("heading", { name: "Tendencia temporal · fecha" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Perfil de calidad por columna" })).toHaveTextContent(
      "Almacenado como Texto · sugerido: Fecha",
    );
    const trendTable = screen.getByRole("table", { name: "Tendencia temporal para fecha" });
    expect(trendTable).toHaveTextContent("2024-02");
    expect(trendTable).toHaveTextContent("36");
    expect(trendTable).toHaveTextContent(localeText("33.3%"));
    const temporalTrend = screen.getByRole("group", { name: "Tendencia temporal · fecha" });
    expect(temporalTrend).toHaveTextContent("Se incluyen 108 de 120 filas interpretables.");
    expect(temporalTrend).toHaveTextContent("Los periodos más antiguos se agruparon");
    expect(screen.getByRole("img", { name: /Serie temporal de fecha por filas/ })).toBeInTheDocument();
    const metric = screen.getByRole("combobox", { name: "Métrica temporal para fecha" });
    expect(metric).toHaveValue("rows");
    fireEvent.change(metric, { target: { value: "percentage" } });
    expect(screen.getByRole("img", { name: /Serie temporal de fecha por porcentaje de valores/ })).toBeInTheDocument();
  });

  it("muestra una tendencia diaria acotada con tabla equivalente", () => {
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile: dailyTemporalProfile }}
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

    expect(screen.getByText(/Conteo de filas por día/)).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Calendario diario para fecha" })).toBeInTheDocument();
    const calendar = screen.getByRole("list", { name: "Calendario diario para fecha" });
    expect(calendar).toHaveTextContent("1 abr");
    expect(screen.getByRole("listitem", { name: /2024-04-02: 0 filas/ })).toBeInTheDocument();
    const trendTable = screen.getByRole("table", { name: "Tendencia temporal para fecha" });
    expect(trendTable).toHaveTextContent("2024-04-02");
    expect(trendTable).toHaveTextContent("2024-04-03");
    expect(trendTable).toHaveTextContent(localeText("50.0%"));
  });

  it("expone un estado vacío cuando no hay días interpretables", () => {
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "ready", profile: emptyDailyTemporalProfile }}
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

    expect(screen.getByRole("group", { name: "Calendario diario para fecha" })).toHaveTextContent(
      "No hay días interpretables para mostrar en esta columna.",
    );
    expect(screen.getByRole("table", { name: "Tendencia temporal para fecha" })).toBeInTheDocument();
  });

  it("calcula y presenta una agregación numérica elegida sobre el dataset completo", async () => {
    const getAggregation = vi
      .spyOn(bridge, "getTemporalAggregation")
      .mockResolvedValue(temporalMeanSeries);
    renderTemporalTrend();

    const metric = screen.getByRole("combobox", { name: "Métrica temporal para fecha" });
    fireEvent.change(metric, { target: { value: "numeric" } });
    const valueColumn = screen.getByRole("combobox", { name: "Columna numérica" });
    expect(valueColumn).toHaveValue("id");
    fireEvent.change(valueColumn, { target: { value: "ventas" } });
    const aggregation = screen.getByRole("combobox", { name: "Agregación" });
    expect(aggregation).toHaveValue("sum");
    fireEvent.change(aggregation, { target: { value: "mean" } });
    fireEvent.click(screen.getByRole("button", { name: "Calcular tendencia" }));

    await waitFor(() => expect(getAggregation).toHaveBeenCalledWith("fecha", "ventas", "mean"));
    const table = await screen.findByRole("table", {
      name: "Tendencia temporal para fecha: Promedio de ventas",
    });
    expect(table).toHaveTextContent("2024-01");
    expect(table).toHaveTextContent("25");
    expect(table).toHaveTextContent("2024-02");
    expect(table).toHaveTextContent("0");
    expect(table).toHaveTextContent("—");
    expect(table).toHaveTextContent("2024-03");
    expect(table).toHaveTextContent("40");
    expect(screen.getByRole("img", { name: /Tendencia temporal: Promedio de ventas por mes/ }))
      .toBeInTheDocument();
    expect(screen.getByText(/Nulos y valores no numéricos se excluyen del cálculo/))
      .toBeInTheDocument();
    expect(document.querySelectorAll(".quality-temporal-line__point")).toHaveLength(2);
    expect(document.querySelectorAll(".quality-temporal-line__path")).toHaveLength(2);
  });

  it("serializa agregaciones entre tendencias y solo permite cancelar desde la propietaria", async () => {
    let resolveAggregation!: (series: TemporalAggregationSeries) => void;
    const pendingAggregation = new Promise<TemporalAggregationSeries>((resolve) => {
      resolveAggregation = resolve;
    });
    let resolveCancellation!: () => void;
    const pendingCancellation = new Promise<void>((resolve) => {
      resolveCancellation = resolve;
    });
    const getAggregation = vi.spyOn(bridge, "getTemporalAggregation").mockReturnValue(pendingAggregation);
    const cancel = vi.spyOn(bridge, "cancelOperation").mockReturnValue(pendingCancellation);
    renderTemporalTrend(multipleTemporalProfile);

    const owner = screen.getByRole("group", { name: "Tendencia temporal · fecha" });
    const nonOwner = screen.getByRole("group", { name: "Tendencia temporal · fecha_entrega" });
    fireEvent.change(within(owner).getByRole("combobox", { name: "Métrica temporal para fecha" }), {
      target: { value: "numeric" },
    });
    fireEvent.change(within(nonOwner).getByRole("combobox", { name: "Métrica temporal para fecha_entrega" }), {
      target: { value: "numeric" },
    });
    fireEvent.change(within(owner).getByRole("combobox", { name: "Columna numérica" }), {
      target: { value: "ventas" },
    });
    fireEvent.change(within(owner).getByRole("combobox", { name: "Agregación" }), {
      target: { value: "mean" },
    });

    fireEvent.click(within(owner).getByRole("button", { name: "Calcular tendencia" }));
    expect(within(owner).getByRole("status")).toHaveTextContent(
      "Calculando una serie temporal con el dataset completo",
    );
    await waitFor(() => expect(getAggregation).toHaveBeenCalledTimes(1));

    const nonOwnerStatus = within(nonOwner).getByRole("status");
    expect(nonOwnerStatus).toHaveTextContent(/espera|en curso|activo/i);
    const nonOwnerCalculate = within(nonOwner).queryByRole("button", { name: "Calcular tendencia" });
    if (nonOwnerCalculate) expect(nonOwnerCalculate).toBeDisabled();
    expect(within(nonOwner).queryByRole("button", { name: "Cancelar cálculo" })).not.toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Cancelar cálculo" })).toHaveLength(1);

    if (nonOwnerCalculate) fireEvent.click(nonOwnerCalculate);
    expect(getAggregation).toHaveBeenCalledTimes(1);
    expect(getAggregation).toHaveBeenCalledWith("fecha", "ventas", "mean");
    expect(cancel).not.toHaveBeenCalled();

    fireEvent.click(within(owner).getByRole("button", { name: "Cancelar cálculo" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledTimes(1));
    expect(cancel).toHaveBeenCalledWith("temporal");
    resolveAggregation(temporalMeanSeries);
    await waitFor(() => expect(within(owner).getByRole("table", {
      name: "Tendencia temporal para fecha: Promedio de ventas",
    })).toBeInTheDocument());
    expect(getAggregation).toHaveBeenCalledTimes(1);
    expect(within(nonOwner).queryByRole("button", { name: "Calcular tendencia" })).not.toBeInTheDocument();

    resolveCancellation();
    const nextCalculation = await within(nonOwner).findByRole("button", { name: "Calcular tendencia" });
    fireEvent.click(nextCalculation);
    await waitFor(() => expect(getAggregation).toHaveBeenCalledTimes(2));
  });

  it("descarta una agregación temporal tardía cuando cambia la revisión del dataset", async () => {
    let resolveAggregation!: (series: TemporalAggregationSeries) => void;
    const pendingAggregation = new Promise<TemporalAggregationSeries>((resolve) => {
      resolveAggregation = resolve;
    });
    vi.spyOn(bridge, "getTemporalAggregation").mockReturnValue(pendingAggregation);
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    const view = renderTemporalTrend(numericTemporalProfile, 0);

    fireEvent.change(screen.getByRole("combobox", { name: "Métrica temporal para fecha" }), {
      target: { value: "numeric" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Calcular tendencia" }));
    await waitFor(() => expect(bridge.getTemporalAggregation).toHaveBeenCalledOnce());

    view.rerender(temporalTrendElement(numericTemporalProfile, 1));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("temporal"));
    expect(screen.getByRole("status")).toHaveTextContent(
      "Elige una métrica y calcula la tendencia sobre todas las filas",
    );

    resolveAggregation(temporalMeanSeries);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Calcular tendencia" })).toBeEnabled();
    });
    expect(screen.queryByRole("table", { name: /Promedio de ventas/ })).not.toBeInTheDocument();
  });

  it("expone progreso y permite cancelar el cálculo de la serie numérica", async () => {
    let rejectAggregation!: (error: Error) => void;
    const pendingAggregation = new Promise<TemporalAggregationSeries>((_resolve, reject) => {
      rejectAggregation = reject;
    });
    vi.spyOn(bridge, "getTemporalAggregation").mockReturnValue(pendingAggregation);
    const cancel = vi.spyOn(bridge, "cancelOperation").mockImplementation(async () => {
      rejectAggregation(new Error("Operación temporal cancelada"));
    });
    renderTemporalTrend();

    fireEvent.change(screen.getByRole("combobox", { name: "Métrica temporal para fecha" }), {
      target: { value: "numeric" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Calcular tendencia" }));
    expect(screen.getByRole("status")).toHaveTextContent(
      "Calculando una serie temporal con el dataset completo",
    );

    fireEvent.click(screen.getByRole("button", { name: "Cancelar cálculo" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("temporal"));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent(
      "Elige una métrica y calcula la tendencia sobre todas las filas",
    ));
    expect(screen.queryByRole("table", { name: /Promedio de ventas/ })).not.toBeInTheDocument();
  });

  it("muestra el error cuando falla la agregación numérica", async () => {
    vi.spyOn(bridge, "getTemporalAggregation").mockRejectedValue(new Error("falló el cálculo local"));
    renderTemporalTrend();

    fireEvent.change(screen.getByRole("combobox", { name: "Métrica temporal para fecha" }), {
      target: { value: "numeric" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Calcular tendencia" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "No se pudo calcular la tendencia numérica: falló el cálculo local",
    );
  });

  it("enseña los conflictos para leerlos, sin resolverlos en Revisar", () => {
    const onResolveConflicts = vi.fn();
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={{
          status: {
          kind: "ready",
          comparison: {
            currentFileName: "datos.csv",
            comparedFileName: "actualizacion.csv",
            currentRowCount: 2,
            comparedRowCount: 2,
            commonRowCount: 2,
            currentOnlyRowCount: 0,
            comparedOnlyRowCount: 0,
            sharedColumns: ["id", "nota"],
            currentOnlyColumns: [],
            comparedOnlyColumns: [],
            schemaCompatible: true,
            keyColumns: ["id"],
            matchedKeyCount: 1,
            currentOnlyKeyCount: 0,
            comparedOnlyKeyCount: 0,
            conflictingKeyCount: 2,
            duplicateKeyCount: 0,
            conflicts: [
              {
                key: ["51"],
                cells: [{ column: "nota", current: null, compared: "ok" }],
              },
              {
                key: ["52"],
                cells: [{ column: "nota", current: "anterior", compared: "nuevo" }],
              },
            ],
            conflictOffset: 0,
            conflictsTruncated: false,
            canConsolidate: false,
            options: { numericTolerance: false, ignoreCase: false, trimSpaces: false },
          },
        },
          keyColumns: ["id"],
          onKeyColumnsChange: () => undefined,
          onCompare: () => undefined,
          onClear: () => undefined,
          onConsolidate: () => undefined,
          onResolveConflicts: onResolveConflicts,
          onConflictPageChange: () => undefined,
          joinStatus: { kind: "idle" },
          joinType: "inner",
          onJoinTypeChange: () => undefined,
          onJoin: () => undefined,
        }}
      />,
    );

    // The conflicts are shown to read; they are resolved in Preparar.
    const conflicts = screen.getByRole("region", { name: "Conflictos" });
    expect(conflicts).toHaveTextContent("Clave 52");
    expect(conflicts).toHaveTextContent("nota: anterior en tu dataset, nuevo en el otro archivo");
    expect(screen.queryByRole("button", { name: "Resolver conflictos" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radio")).not.toBeInTheDocument();
    expect(onResolveConflicts).not.toHaveBeenCalled();
  });

  it("una página sin filas no muestra un rango invertido (FUN-50)", () => {
    render(<DatasetPreviewPanel dataset={{ ...dataset, rows: [] }} pageOffset={100} pageLoading={false} onPageChange={vi.fn()} />);
    expect(screen.getByText("Esta página no tiene filas; el dataset tiene 120.")).toBeInTheDocument();
    expect(screen.queryByText(/Filas 101/)).not.toBeInTheDocument();
  });

  it("anuncia el rango, representa null y solicita saltos exactos de 50", () => {
    const onPageChange = vi.fn();
    render(
      <DatasetPreviewPanel
        dataset={dataset}
        pageOffset={50}
        pageLoading={false}
        onPageChange={onPageChange}
      />,
    );

    expect(screen.getByLabelText("Vista previa del dataset")).toHaveAttribute("tabindex", "0");
    expect(screen.getByText("Filas 51–52 de 120")).toHaveAttribute("aria-live", "polite");
    expect(screen.getByText("nulo")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Anterior" }));
    fireEvent.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(onPageChange).toHaveBeenNthCalledWith(1, 0);
    expect(onPageChange).toHaveBeenNthCalledWith(2, 100);
  });

  it("la cabecera mantiene nombre y tipo cortos y describe el perfil con aria-describedby (AUD-051)", () => {
    render(<DatasetPreviewPanel dataset={dataset} pageOffset={0} pageLoading={false} onPageChange={vi.fn()} profile={profile} />);
    const header = screen.getByRole("columnheader", { name: /^id / });
    expect(header.getAttribute("aria-label")).toMatch(/^id \S+/);
    const describedBy = header.getAttribute("aria-describedby");
    expect(describedBy).toBeTruthy();
    const block = document.getElementById(describedBy ?? "");
    expect(block).toHaveClass("col-profile");
    expect(header).toContainElement(block);
    expect(block).toHaveTextContent(/sin nulos/);
    // Without a profile for the column there is nothing to describe.
    expect(screen.getByRole("columnheader", { name: /^nota / })).not.toHaveAttribute("aria-describedby");
  });

  it("reserva el hueco del perfil con un esqueleto mientras llega y lo sustituye al llegar (AUD-068)", () => {
    const view = (props: { profile?: DatasetProfile; profilePending?: boolean }) => (
      <DatasetPreviewPanel dataset={dataset} pageOffset={0} pageLoading={false} onPageChange={vi.fn()} {...props} />
    );
    const { rerender } = render(view({ profilePending: true }));
    const headers = screen.getAllByRole("columnheader");
    for (const header of headers) {
      const skeleton = header.querySelector(".col-profile--pending");
      expect(skeleton).not.toBeNull();
      expect(skeleton).toHaveAttribute("aria-hidden", "true");
      expect(skeleton).toHaveTextContent("");
      expect(skeleton).not.toHaveAttribute("id");
      expect(header).not.toHaveAttribute("aria-describedby");
    }
    expect(document.querySelector(".preview-note--pending")).toHaveAttribute("aria-hidden", "true");

    rerender(view({ profile, profilePending: false }));
    expect(document.querySelector(".col-profile--pending")).toBeNull();
    expect(document.querySelector(".preview-note--pending")).toBeNull();
    expect(screen.getByRole("columnheader", { name: /^id / }).querySelector(".col-profile")).not.toBeNull();

    // A profile that will not come leaves no skeleton behind.
    rerender(view({ profilePending: false }));
    expect(document.querySelector(".col-profile")).toBeNull();
  });
});

describe("DatasetPreviewPanel · carga de página", () => {
  it("bloquea la navegación mientras carga y ofrece cancelar sin manejador explícito", () => {
    render(
      <DatasetPreviewPanel dataset={dataset} pageOffset={50} pageLoading onPageChange={() => undefined} />,
    );

    expect(screen.getByRole("button", { name: "Anterior" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Cargando…" })).toBeDisabled();
    const cancel = screen.getByRole("button", { name: "Cancelar carga" });
    expect(cancel).toBeEnabled();
    fireEvent.click(cancel);
    expect(screen.getByRole("button", { name: "Cancelar carga" })).toBeInTheDocument();
  });
});

describe("ReviewPhase · consulta SQL local", () => {
  const idleComparison = {
    status: { kind: "idle" as const },
    keyColumns: [],
    onKeyColumnsChange: () => undefined,
    onCompare: () => undefined,
    onClear: () => undefined,
    onConsolidate: () => undefined,
    onResolveConflicts: () => undefined,
    onConflictPageChange: () => undefined,
    joinStatus: { kind: "idle" as const },
    joinType: "inner" as const,
    onJoinTypeChange: () => undefined,
    onJoin: () => undefined,
  };
  function renderQueryPanel(props: Partial<Parameters<typeof SqlPanelHarness>[0]> = {}) {
    return render(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={idleComparison}
        {...props}
      />,
    );
  }

  it("muestra el error de una consulta fallida y lo anota en el historial", async () => {
    vi.spyOn(bridge, "queryDataset").mockRejectedValue(new Error("columna desconocida"));
    renderQueryPanel();

    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));

    await waitFor(() => expect(screen.getByText(/columna desconocida/)).toBeInTheDocument());
    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Error");
  });

  it("anota como cancelada una consulta que falla después de pedir cancelarla", async () => {
    let rejectQuery: (error: unknown) => void = () => undefined;
    vi.spyOn(bridge, "queryDataset").mockReturnValue(
      new Promise((_, reject) => {
        rejectQuery = reject;
      }),
    );
    vi.spyOn(bridge, "cancelOperation").mockReturnValue(new Promise(() => undefined));
    renderQueryPanel();

    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar consulta" }));
    rejectQuery("interrumpida");

    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Consulta cancelada"));
    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Cancelada");
  });

  it("explica que no se pudo cancelar la consulta", async () => {
    vi.spyOn(bridge, "queryDataset").mockReturnValue(new Promise(() => undefined));
    vi.spyOn(bridge, "cancelOperation").mockRejectedValue("sin respuesta");
    renderQueryPanel();

    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancelar consulta" }));

    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent("No se pudo cancelar la consulta: sin respuesta"),
    );
  });

  it("recuerda el motor de consulta elegido y lo usa en la siguiente consulta", async () => {
    vi.spyOn(bridge, "queryDataset").mockResolvedValue({
      engine: "polars",
      columns: [{ name: "id", dataType: "Int64" }],
      rowCount: 1,
      offset: 0,
      rows: [["1"]],
      truncated: false,
    });
    renderQueryPanel();

    fireEvent.change(screen.getByRole("combobox", { name: "Motor de consulta" }), {
      target: { value: "duckdb" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ejecutar consulta" }));

    await waitFor(() => expect(bridge.queryDataset).toHaveBeenCalledWith(expect.any(String), "duckdb"));
  });

  it("recuerda las filas de muestra elegidas aunque la fase no reciba un manejador", () => {
    window.localStorage.removeItem("columnia.analysis-sample-rows");
    render(
      <ReviewPhase
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={idleComparison}
      />,
    );

    fireEvent.change(screen.getByRole("combobox", { name: "Filas de muestra para correlaciones" }), {
      target: { value: "10000" },
    });

    expect(screen.getByRole("combobox", { name: "Filas de muestra para correlaciones" })).toHaveValue("10000");
    expect(window.localStorage.getItem("columnia.analysis-sample-rows")).toBe("10000");
  });

  it("con una comparación cargada la consulta nombra la tabla compared en lenguaje llano", () => {
    renderQueryPanel({ comparison: { ...idleComparison, status: { kind: "ready" } as never } });

    expect(screen.getByText(/en la consulta se llama compared/)).toBeInTheDocument();
    expect(screen.queryByText(/JOIN INNER/)).not.toBeInTheDocument();
    expect(screen.getByText(/SELECT id, segmento FROM dataset LEFT JOIN compared/)).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Habitual (Polars)" })).toBeInTheDocument();
  });

  it("muestra el historial de consultas que llega de un proyecto abierto", () => {
    const view = renderQueryPanel({ sqlHistory: [] });
    view.rerender(
      <SqlPanelHarness
        datasetStatus={createReadyDatasetStatus(dataset)}
        profileStatus={{ kind: "idle" }}
        reviewTab="diagnosis"
        onTabChange={() => undefined}
        onPageChange={() => undefined}
        onCancelProfile={() => undefined}
        comparison={idleComparison}
        sqlHistory={[{ id: 4, outcome: "success", durationMs: 12, rowCount: 3 }]}
      />,
    );

    expect(screen.getByRole("list", { name: "Historial de consultas SQL" })).toHaveTextContent("Completada");
  });

  it("asocia el motivo de ocupado a la paginación solo mientras cambia de página (AUD-059)", () => {
    const { rerender } = render(
      <DatasetPreviewPanel dataset={dataset} pageOffset={50} pageLoading onPageChange={vi.fn()} />,
    );
    expect(screen.getByRole("button", { name: "Anterior" })).toHaveAttribute("aria-describedby", "busy-reason");
    expect(screen.getByRole("button", { name: "Cargando…" })).toHaveAttribute("aria-describedby", "busy-reason");
    rerender(<DatasetPreviewPanel dataset={dataset} pageOffset={50} pageLoading={false} onPageChange={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Anterior" })).not.toHaveAttribute("aria-describedby");
    expect(screen.getByRole("button", { name: "Siguiente" })).not.toHaveAttribute("aria-describedby");
  });
});
