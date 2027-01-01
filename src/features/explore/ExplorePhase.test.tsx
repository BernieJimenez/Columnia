import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as bridge from "../../bridge";
import type { DatasetPreview, ExploreLayout, ExplorePanel } from "../../bridge";
import { ExplorePhase } from "./ExplorePhase";
import {
  axisTicks,
  binLabel,
  compactAmount,
  filledPeriods,
  leadingBar,
  metricFromKey,
  metricKey,
  percentOf,
  periodLabel,
  trendScale,
  wholeOf,
  filterLabel,
  ignoredRowsText,
  isPeriodSelected,
  isRangeSelected,
  isValueSelected,
  kpiLabel,
  kpiValue,
  toggleChart,
  toggleExpanded,
  togglePeriod,
  toggleRange,
  toggleValue,
  valueLabel,
} from "./exploreModel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const dataset: DatasetPreview = {
  fileName: "ventas.csv",
  fileSizeBytes: 100,
  rowCount: 8,
  columnCount: 3,
  columns: [],
  rows: [],
};

const panel = (rowCount: number): ExplorePanel => ({
  rowCount,
  totalRowCount: 8,
  metric: { kind: "rows" },
  kpis: [
    { kind: "count", column: null, value: rowCount },
    { kind: "median", column: "precio", value: 450 },
  ],
  categories: [
    { column: "estado", bars: [{ value: "CA", count: 3 }, { value: "FL", count: 3 }, { value: null, count: 2 }], otherCount: 0, distinctCount: 3 },
  ],
  options: { categories: ["estado", "ciudad"], measures: ["precio", "metros"], metrics: [{ kind: "sum", column: "precio" }, { kind: "average", column: "precio" }, { kind: "sum", column: "metros" }, { kind: "average", column: "metros" }], dates: ["fecha", "alta"], textDates: [] },
  histogram: { column: "precio", bins: [{ lower: 100, upper: 450, count: 4 }, { lower: 450, upper: 800, count: 4 }], ignoredCount: 0, integer: false },
  trend: { column: "fecha", granularity: "month", points: [{ period: "2025-01", count: 2 }, { period: "2025-02", count: 6 }] },
});

describe("exploreModel", () => {
  it("keeps one filter per column and toggles its values", () => {
    let filters = toggleValue([], "estado", "FL");
    filters = toggleValue(filters, "estado", null);
    expect(filters).toEqual([{ column: "estado", values: ["FL", null] }]);
    expect(isValueSelected(filters, "estado", null)).toBe(true);
    expect(filterLabel(filters[0])).toBe("estado: FL, nulo");
    filters = toggleValue(toggleValue(filters, "estado", "FL"), "estado", null);
    expect(filters).toEqual([]);
  });

  it("treats two spellings of a value as the one bar the engine draws", () => {
    // Another filter can change which spelling names the bar.
    const filters = toggleValue([], "ciudad", "Cali");
    expect(isValueSelected(filters, "ciudad", "cali")).toBe(true);
    expect(isValueSelected(filters, "ciudad", "Cáli")).toBe(false);
    expect(isValueSelected(filters, "ciudad", null)).toBe(false);
    expect(toggleValue(filters, "ciudad", "CALI")).toEqual([]);
  });

  it("replaces the histogram range and clears it on a second click", () => {
    let filters = toggleRange([], "precio", 100, 450);
    filters = toggleRange(filters, "precio", 450, 800);
    expect(filters).toEqual([{ column: "precio", range: { min: 450, max: 800 } }]);
    expect(isRangeSelected(filters, "precio", 450, 800)).toBe(true);
    expect(toggleRange(filters, "precio", 450, 800)).toEqual([]);
  });

  it("filters by one trend period, picks charts and spaces the axis", () => {
    let filters = togglePeriod([], "fecha", "2025-01");
    filters = togglePeriod(filters, "fecha", "2025-02");
    expect(filters).toEqual([{ column: "fecha", period: "2025-02" }]);
    expect(isPeriodSelected(filters, "fecha", "2025-02")).toBe(true);
    expect(filterLabel(filters[0])).toBe("fecha: feb 2025");
    expect(togglePeriod(filters, "fecha", "2025-02")).toEqual([]);

    expect(toggleChart({}, ["estado"], "ciudad")).toEqual({ categories: ["estado", "ciudad"] });
    expect(toggleChart({ categories: ["estado", "ciudad"] }, [], "estado")).toEqual({ categories: ["ciudad"] });
    expect(toggleChart({}, ["a", "b", "c", "d", "e", "f"], "g").categories).toHaveLength(6);
    expect(toggleExpanded({}, "estado")).toEqual({ expanded: ["estado"] });
    expect(toggleExpanded({ expanded: ["estado"] }, "estado")).toEqual({ expanded: [] });
    const bins = (edges: number[]) => edges.slice(0, -1).map((lower, index) => ({ lower, upper: edges[index + 1]! }));
    // Three to five marks at round, equal steps (1, 2, 2.5, 5 x 10^n); the axis is continuous.
    expect(axisTicks(bins([0, 100, 200])).map((tick) => tick.value)).toEqual([0, 50, 100, 150, 200]);
    const many = axisTicks(bins([0, 50, 100, 150, 200, 250, 300, 350, 400, 450, 500]));
    expect(many.map((tick) => tick.value)).toEqual([0, 200, 400]);
    expect(many.map((tick) => tick.position)).toEqual([0, 0.4, 0.8]);
    // 14 bins of 50: 0, 200, 400, 600 (no longer 0, 200, 350, 550, 700).
    const fourteen = axisTicks(bins(Array.from({ length: 15 }, (_, index) => index * 50)));
    expect(fourteen.map((tick) => tick.value)).toEqual([0, 200, 400, 600]);
    const gaps = fourteen.slice(1).map((tick, index) => tick.value - fourteen[index]!.value);
    expect(new Set(gaps).size).toBe(1);
    // A mark that is not on a bin edge sits proportionally inside its bin.
    expect(axisTicks(bins([100, 450, 800])).map((tick) => [tick.value, tick.position])).toEqual([
      [200, 100 / 350 / 2], [400, 300 / 350 / 2], [600, 0.5 + 150 / 350 / 2], [800, 1],
    ]);
    // Decimals and years keep round steps without floating-point noise.
    expect(axisTicks(bins([0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8])).map((tick) => tick.value)).toEqual([0, 0.2, 0.4, 0.6, 0.8]);
    expect(axisTicks(bins([1990, 1995, 2000, 2005, 2010])).map((tick) => tick.value)).toEqual([1990, 1995, 2000, 2005, 2010]);
    for (const set of [many, fourteen]) {
      expect(set.length).toBeGreaterThanOrEqual(3);
      expect(set.length).toBeLessThanOrEqual(5);
    }
    expect(axisTicks([{ lower: 5, upper: 5 }])).toEqual([{ value: 5, position: 0 }]);
    expect(axisTicks([])).toEqual([]);
  });

  it("labels whole-number bins and the rows a measure leaves out (TXT-06, FUN-78)", () => {
    expect(binLabel(1925, 1930, true, false, true)).toBe("1925 a 1929");
    expect(binLabel(1995, 1999, true, true, true)).toBe("1995 a 1999");
    expect(binLabel(3, 4, true, false, false)).toBe("3");
    expect(ignoredRowsText(0)).toBeNull();
    expect(ignoredRowsText(1)).toBe("1 fila sin número no cuenta");
  });

  it("writes a range filter like the histogram bin it came from", () => {
    const histogram = { column: "precio", bins: [{ lower: 100, upper: 150, count: 1 }, { lower: 150, upper: 200, count: 1 }], ignoredCount: 0, integer: true };
    expect(filterLabel({ column: "precio", range: { min: 100, max: 150, exclusiveMax: true } }, histogram)).toBe("precio: 100 a 149");
    expect(filterLabel({ column: "precio", range: { min: 150, max: 200 } }, histogram)).toBe("precio: 150 a 200");
    const years = { column: "anio", bins: [{ lower: 1925, upper: 1930, count: 1 }, { lower: 1930, upper: 1934, count: 1 }], ignoredCount: 0, integer: true };
    expect(filterLabel({ column: "anio", range: { min: 1925, max: 1930, exclusiveMax: true } }, years)).toBe("anio: 1925 a 1929");
    expect(filterLabel({ column: "x", range: { min: 1, max: 2 } })).toBe("x: 1 a 2");
    expect(kpiValue({ kind: "median", column: "precio", value: null })).toBe("sin valores numéricos");
    expect(valueLabel(null)).toBe("nulo");
    // A decimal reads with a comma, as in the tables; a text is never touched.
    expect(valueLabel("0.105", "Float64")).toBe("0,105");
    expect(valueLabel("2.0", "Float64")).toBe("2");
    expect(valueLabel("1.5", "String")).toBe("1.5");
    expect(filterLabel({ column: "descuento", values: ["0.105", null] }, null, "Float64")).toBe("descuento: 0,105, nulo");
  });

  it("names the indicators in plain words", () => {
    expect(kpiLabel({ kind: "count", column: null, value: 1 })).toBe("Filas");
    expect(kpiLabel({ kind: "mean", column: "sqfeet", value: 1 })).toBe("Media de sqfeet");
  });
});

describe("ExplorePhase", () => {
  it("shows the panel and filters every chart when a bar is pressed", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel")
      .mockResolvedValueOnce(panel(8))
      .mockResolvedValueOnce(panel(3));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);

    const chart = await screen.findByRole("region", { name: "Filas por estado" });
    expect(within(chart).getByRole("button", { name: /nulo: 2 filas/ })).toBeInTheDocument();
    // AUD-070: the value is readable in full on hover even when the label is cut; "nulo" is never cut, so it carries no title.
    expect(within(chart).getByText("CA")).toHaveAttribute("title", "CA");
    expect(within(chart).getByText("nulo")).not.toHaveAttribute("title");
    expect(screen.getByText("Mediana de precio")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 2, name: "Gráficos" })).toBeInTheDocument();
    // Each bar chart says in its own heading what a bar counts.
    expect(within(chart).getByText("Filas por valor")).toBeInTheDocument();
    expect(getPanel).toHaveBeenCalledWith([], {});

    fireEvent.click(within(chart).getByRole("button", { name: /FL/ }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([{ column: "estado", values: ["FL"] }], {}));
    expect(await screen.findByText("de 8")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Quitar filtro estado: FL" })).toBeInTheDocument();
    // With a filter, the numbers say which rows they count.
    expect(screen.getByText("Columnia eligió estos gráficos sobre 3 de 8 filas (filtradas).")).toBeInTheDocument();
    // Said once, in the header; the live region only speaks the filtered count.
    expect(screen.queryByText(/Los gráficos usan todas las filas/)).not.toBeInTheDocument();
    expect(screen.getByText("3 filas de 8 cumplen los filtros.")).toHaveClass("visually-hidden");

    fireEvent.click(screen.getByRole("button", { name: /precio de 450 a 800/ }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([
      { column: "estado", values: ["FL"] },
      { column: "precio", range: { min: 450, max: 800 } },
    ], {}));
  });

  it("lets the person choose the charts and go back to the automatic panel", async () => {
    const many: ExplorePanel = {
      ...panel(8),
      categories: [{ column: "estado", bars: [{ value: "CA", count: 3 }], otherCount: 5, distinctCount: 14 }],
    };
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(many);
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);

    const customize = await screen.findByRole("button", { name: "Personalizar" });
    expect(customize).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByText(/Columnia eligió estos gráficos/)).toBeInTheDocument();
    fireEvent.click(customize);
    expect(screen.getByRole("checkbox", { name: "estado" })).toBeChecked();

    fireEvent.click(screen.getByRole("checkbox", { name: "ciudad" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { categories: ["estado", "ciudad"] }));
    expect(screen.getByText(/Tú elegiste estos gráficos/)).toBeInTheDocument();

    fireEvent.change(screen.getByRole("combobox", { name: "Otra medida" }), { target: { value: "sum:metros" } });
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { categories: ["estado", "ciudad"], metric: { kind: "sum", column: "metros" }, measure: "metros" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Fecha" }), { target: { value: "alta" } });
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { categories: ["estado", "ciudad"], metric: { kind: "sum", column: "metros" }, measure: "metros", date: "alta" }));

    fireEvent.click(screen.getByRole("button", { name: "Volver a lo automático" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], {}));

    // «Otros 13 valores» opens every value of that chart, and closes again.
    expect(screen.getByText(/Otros 13 valores: 5 filas/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Ver todos los valores de estado" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { expanded: ["estado"] }));
    fireEvent.click(screen.getByRole("button", { name: "Ver menos los valores de estado" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { expanded: [] }));

    // The trend filters like any other chart.
    fireEvent.click(screen.getByRole("button", { name: "feb 2025: 6 filas" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([{ column: "fecha", period: "2025-02" }], { expanded: [] }));
    expect(screen.getByRole("button", { name: "Quitar filtro fecha: feb 2025" })).toBeInTheDocument();
  });

  it("waits for the analysis and explains a failure", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockRejectedValue(new Error("sin perfil"));
    const view = render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady={false} />);
    expect(screen.getByRole("status")).toHaveTextContent("Analizando la calidad");
    expect(getPanel).not.toHaveBeenCalled();

    view.rerender(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(await screen.findByRole("alert")).toHaveTextContent("No se pudo preparar el panel: sin perfil");

    getPanel.mockResolvedValueOnce(panel(8));
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(await screen.findByRole("region", { name: "Filas por estado" })).toBeInTheDocument();
    expect(getPanel).toHaveBeenCalledTimes(2);
  });

  it("filters a histogram bar as it counts it: [a, b) except the last bar", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);

    fireEvent.click(await screen.findByRole("button", { name: /precio de 100 a 450/ }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([
      { column: "precio", range: { min: 100, max: 450, exclusiveMax: true } },
    ], {}));
  });

  it("reads each chart as a table and moves between columns with the arrows (ACC-18)", async () => {
    const months = Array.from({ length: 30 }, (_, index) => ({
      period: `${2023 + Math.floor(index / 12)}-${String((index % 12) + 1).padStart(2, "0")}`,
      count: 1,
    }));
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({ ...panel(8), trend: { column: "fecha", granularity: "month", points: months } });
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);

    const histogram = await screen.findByRole("region", { name: "Distribución de precio" });
    fireEvent.click(within(histogram).getByText("Ver como tabla"));
    const histogramTable = within(histogram).getByRole("table", { name: "Filas por tramo de precio" });
    expect(within(histogramTable).getAllByRole("row")).toHaveLength(3);

    // More than 24 months are summarised by year in the table.
    const trend = screen.getByRole("region", { name: "Filas en el tiempo por fecha" });
    const trendTable = within(trend).getByRole("table", { name: "Filas por año de fecha" });
    expect(within(trendTable).getAllByRole("row").map((row) => row.textContent)).toEqual([
      "AñoFilas", "202312", "202412", "20256",
    ]);

    // One Tab stop per chart; the arrows move between its columns.
    const columns = within(histogram).getAllByRole("button", { name: /^precio de/ });
    expect(columns.map((column) => column.tabIndex)).toEqual([0, -1]);
    columns[0]!.focus();
    fireEvent.keyDown(columns[0]!, { key: "ArrowRight" });
    expect(columns[1]).toHaveFocus();
    fireEvent.keyDown(columns[1]!, { key: "Home" });
    expect(columns[0]).toHaveFocus();
  });

  it("keeps the filters on screen after a failure so they can be removed (UX-01)", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel")
      .mockResolvedValueOnce(panel(8))
      .mockRejectedValueOnce(new Error("columna renombrada"))
      .mockResolvedValueOnce(panel(8));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);

    const chart = await screen.findByRole("region", { name: "Filas por estado" });
    fireEvent.click(within(chart).getByRole("button", { name: /FL/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("columna renombrada");
    expect(screen.getByRole("button", { name: "Quitar filtro estado: FL" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Quitar filtros y volver a lo automático" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], {}));
    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
  });

  it("announces the first panel while it is computed (UX-11)", async () => {
    let resolve!: (value: ExplorePanel) => void;
    vi.spyOn(bridge, "getExplorePanel").mockReturnValue(new Promise((done) => { resolve = done; }));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(screen.getByRole("status")).toHaveTextContent("Preparando el panel…");
    resolve(panel(8));
    expect(await screen.findByRole("region", { name: "Filas por estado" })).toBeInTheDocument();
    expect(screen.queryByText("Preparando el panel…")).not.toBeInTheDocument();
  });

  it("says how many rows a measure left out and writes years as years (FUN-78, TXT-06)", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(8),
      kpis: [
        { kind: "count", column: null, value: 8 },
        { kind: "median", column: "release_year", value: 1927, ignoredCount: 2 },
      ],
      histogram: {
        column: "release_year",
        bins: [{ lower: 1925, upper: 1930, count: 3 }, { lower: 1930, upper: 1934, count: 3 }],
        ignoredCount: 2,
        integer: true,
      },
    });
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(await screen.findByText("2 filas sin número no cuentan")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "release_year de 1925 a 1929: 3 filas" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "release_year de 1930 a 1934: 3 filas" })).toBeInTheDocument();
    expect(screen.getByText(/2 filas sin número no cuentan: no aparece en ningún tramo/)).toBeInTheDocument();
  });

  it("explains a panel without charts and suggests interpreting text dates (UX-09)", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(1),
      totalRowCount: 1,
      categories: [],
      histogram: null,
      trend: null,
      options: { categories: [], measures: [], metrics: [], dates: [], textDates: ["fecha"] },
    });
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    // One notice with the reason and the way out; nothing that only makes sense with charts.
    const notice = (await screen.findByText(/Con una sola fila no hay distribución que mostrar/)).closest(".explore__info")! as HTMLElement;
    expect(notice).toHaveTextContent(/«fecha» parece una fecha guardada como texto/);
    expect(screen.queryByRole("button", { name: "Personalizar" })).not.toBeInTheDocument();
    expect(screen.queryByText(/cumplen los filtros/)).not.toBeInTheDocument();
    expect(within(notice).queryByRole("button")).not.toBeInTheDocument();
  });

  it("offers a button to Limpiar when a date is saved as text and nothing can be charted", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(5),
      categories: [],
      histogram: null,
      trend: null,
      options: { categories: [], measures: [], metrics: [], dates: [], textDates: ["fecha"] },
    });
    const onGoToPrepare = vi.fn();
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady onGoToPrepare={onGoToPrepare} />);
    fireEvent.click(await screen.findByRole("button", { name: "Interpretar fechas en Limpiar" }));
    expect(onGoToPrepare).toHaveBeenCalledTimes(1);
  });

  it("starts from the filters a reopened project kept and reports changes (UX-09)", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const onFiltersChange = vi.fn();
    render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={[{ column: "estado", values: ["FL"] }]}
      onFiltersChange={onFiltersChange}
    />);
    await waitFor(() => expect(getPanel).toHaveBeenCalledWith([{ column: "estado", values: ["FL"] }], {}));
    fireEvent.click(await screen.findByRole("button", { name: "Quitar filtro estado: FL" }));
    await waitFor(() => expect(onFiltersChange).toHaveBeenLastCalledWith([]));
  });
  it("names every text date when several columns could be a trend (UX-09)", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(5),
      categories: [],
      histogram: null,
      trend: null,
      options: { categories: [], measures: [], metrics: [], dates: [], textDates: ["alta", "baja"] },
    });
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(await screen.findByText(/«alta», «baja» parecen fechas guardadas como texto/)).toBeInTheDocument();
    expect(screen.getByText(/Ninguna columna sirve para un gráfico/)).toBeInTheDocument();
  });

  it("clears every filter at once and drops them when the data changes", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const onFiltersChange = vi.fn();
    const filters = [{ column: "estado", values: ["FL"] }, { column: "precio", range: { min: 450, max: 800 } }];
    const view = render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={filters}
      onFiltersChange={onFiltersChange}
    />);
    fireEvent.click(await screen.findByRole("button", { name: "Quitar filtros" }));
    await waitFor(() => expect(onFiltersChange).toHaveBeenLastCalledWith([]));
    expect(screen.queryByRole("button", { name: /Quitar filtro estado/ })).not.toBeInTheDocument();

    // A new revision of the data starts without filters: their values may no longer exist.
    view.unmount();
    const reopened = render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={filters}
      onFiltersChange={onFiltersChange}
    />);
    expect(await screen.findByRole("button", { name: "Quitar filtro estado: FL" })).toBeInTheDocument();
    reopened.rerender(<ExplorePhase
      dataset={dataset}
      datasetRevision={2}
      profileReady
      initialFilters={filters}
      onFiltersChange={onFiltersChange}
    />);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Quitar filtro estado: FL" })).not.toBeInTheDocument());
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], {}));
  });

  it("keeps the chosen measure and charts when the data changes, and leaves out only what is gone", async () => {
    const chosen = { metric: { kind: "average", column: "metros" }, measure: "metros", categories: ["ciudad", "estado"] } as const;
    const layout: ExploreLayout = { ...chosen, categories: [...chosen.categories] };
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const onLayoutChange = vi.fn();
    const phase = (revision: number) => (
      <ExplorePhase dataset={dataset} datasetRevision={revision} profileReady initialLayout={layout} onLayoutChange={onLayoutChange} />
    );
    const view = render(phase(1));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], layout));
    expect(await screen.findByText(/Tú elegiste estos gráficos/)).toBeInTheDocument();
    getPanel.mockClear();
    view.rerender(phase(2));
    await waitFor(() => expect(getPanel).toHaveBeenCalledExactlyOnceWith([], layout));

    // The cleaning took «metros» away: the engine refuses it, the charts stay.
    const left = { ...panel(3), options: { ...panel(3).options, measures: ["precio"] } };
    getPanel.mockClear();
    getPanel.mockImplementation(async (_filters, asked) => {
      if (asked?.metric) throw new Error("La columna 'metros' no se puede usar en este gráfico.");
      return left;
    });
    view.rerender(phase(3));
    await waitFor(() => expect(onLayoutChange).toHaveBeenLastCalledWith({ categories: ["ciudad", "estado"] }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { categories: ["ciudad", "estado"] }));
    expect(screen.getByText("Se quitó de Gráficos lo que ya no está en los datos.")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("moves the focus to a neighbour when a filter is removed, and announces it", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const filters = [
      { column: "estado", values: ["FL"] },
      { column: "precio", range: { min: 450, max: 800 } },
      { column: "fecha", period: "2025-02" },
    ];
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady initialFilters={filters} />);
    // The live region wraps the summary only, never the buttons.
    const status = (await screen.findByText(/de 8 cumplen los filtros/)).closest("[role=status]")! as HTMLElement;
    expect(within(status).queryAllByRole("button")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Personalizar" }).closest("[role=status]")).toBeNull();

    // The middle chip goes: the next one gets the focus.
    fireEvent.click(await screen.findByRole("button", { name: "Quitar filtro precio: 450 a 800" }));
    expect(await screen.findByRole("button", { name: "Quitar filtro fecha: feb 2025" })).toHaveFocus();
    expect(status).toHaveTextContent("Filtro quitado: precio: 450 a 800.");
    // The last one goes: the previous one.
    fireEvent.click(screen.getByRole("button", { name: "Quitar filtro fecha: feb 2025" }));
    expect(await screen.findByRole("button", { name: "Quitar filtro estado: FL" })).toHaveFocus();
    // The only one goes: the chart that made it.
    fireEvent.click(screen.getByRole("button", { name: "Quitar filtro estado: FL" }));
    // The chart that made it, on the bar that made it (FL, the second), not the first.
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Filas por estado" })).getAllByRole("button")[1]).toHaveFocus());
  });

  it("leaves the focus on «Personalizar» after «Quitar filtros» and says so", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={[{ column: "estado", values: ["FL"] }, { column: "precio", range: { min: 450, max: 800 } }]}
    />);
    fireEvent.click(await screen.findByRole("button", { name: "Quitar filtros" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Personalizar" })).toHaveFocus());
    expect(screen.getByRole("status")).toHaveTextContent("Filtros quitados.");
  });

  it("says when changing the measure removed its filter", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={[{ column: "precio", range: { min: 450, max: 800 } }]}
    />);
    fireEvent.click(await screen.findByRole("button", { name: "Personalizar" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Otra medida" }), { target: { value: "sum:metros" } });
    expect(await screen.findByRole("status")).toHaveTextContent("Se quitó el filtro precio: 450 a 800 al cambiar la medida.");
  });

  it("walks the bars of a bar chart with the arrows, one Tab stop, and names them like the columns", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    const chart = await screen.findByRole("region", { name: "Filas por estado" });
    const bars = within(chart).getAllByRole("button");
    expect(bars.map((bar) => bar.getAttribute("aria-label"))).toEqual(["CA: 3 filas", "FL: 3 filas", "nulo: 2 filas"]);
    expect(bars.map((bar) => bar.tabIndex)).toEqual([0, -1, -1]);
    bars.forEach((bar) => expect(bar).toHaveAttribute("aria-pressed", "false"));
    bars[0]!.focus();
    fireEvent.keyDown(bars[0]!, { key: "ArrowDown" });
    expect(bars[1]).toHaveFocus();
    fireEvent.keyDown(bars[1]!, { key: "End" });
    expect(bars[2]).toHaveFocus();
    fireEvent.keyDown(bars[2]!, { key: "ArrowUp" });
    expect(bars[1]).toHaveFocus();
  });

  it("keeps the axis inside the box that scrolls and the whole range outside it", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    const { container } = render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    const bin = await screen.findByRole("button", { name: /precio de 100 a 450/ });
    expect(bin).not.toHaveAttribute("title");
    expect(bin.closest(".explore__scroll")!.querySelector(".explore__axis")).not.toBeNull();
    expect(container.querySelectorAll(".explore__scroll")).toHaveLength(2);
    // Outside the scrolling box, so it is always visible.
    const ranges = [...container.querySelectorAll(".explore__range")];
    expect(ranges.map((range) => range.textContent)).toEqual(["De ene 2025 a feb 2025", "De 100 a 800"]);
    ranges.forEach((range) => expect(range.closest(".explore__scroll")).toBeNull());
    // Round, equal steps (200, 400, 600, 800), placed proportionally along the continuous axis.
    const ticks = [...bin.closest(".explore__scroll")!.querySelectorAll<HTMLElement>(".explore__axis span")];
    expect(ticks.map((tick) => tick.textContent)).toEqual(["200", "400", "600", "800"]);
    expect(ticks.map((tick) => parseFloat(tick.style.left))).toEqual([
      expect.closeTo(100 / 350 / 2 * 100, 5), expect.closeTo(300 / 350 / 2 * 100, 5), expect.closeTo((0.5 + 150 / 350 / 2) * 100, 5), 100,
    ]);
  });

  it("reads the focused, hovered or selected column in a line that screen readers skip", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    const { container } = render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    const bin = await screen.findByRole("button", { name: /precio de 450 a 800/ });
    const readings = () => [...container.querySelectorAll(".explore__reading")].map((line) => line.textContent);
    expect(readings()).toEqual(["Enfoca o toca un periodo para leer su cifra.", "Enfoca o toca un tramo para leer sus filas."]);
    container.querySelectorAll(".explore__reading").forEach((line) => expect(line).toHaveAttribute("aria-hidden", "true"));
    act(() => bin.focus());
    expect(readings()[1]).toBe("precio de 450 a 800: 4 filas");
    fireEvent.pointerOver(screen.getByRole("button", { name: "ene 2025: 2 filas" }));
    expect(readings()[0]).toBe("ene 2025: 2 filas");
    fireEvent.pointerLeave(screen.getByRole("button", { name: "ene 2025: 2 filas" }).closest(".explore__scroll")!);
    expect(readings()[0]).toBe("Enfoca o toca un periodo para leer su cifra.");
    // A tap selects: the selected column stays on the line once the focus leaves.
    fireEvent.click(screen.getByRole("button", { name: "feb 2025: 6 filas" }));
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    expect(readings()[0]).toBe("feb 2025: 6 filas");
  });

  it("notes the busiest period like the tallest bin", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(await screen.findByText(/El periodo con más filas es feb 2025, con 6 filas/)).toBeInTheDocument();
  });

  it("offers «Deshacer» after the measure change removed a filter, and restores measure and filter", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={[{ column: "precio", range: { min: 450, max: 800 } }]}
    />);
    fireEvent.click(await screen.findByRole("button", { name: "Personalizar" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Otra medida" }), { target: { value: "sum:metros" } });
    const undo = await screen.findByRole("button", { name: "Deshacer" });
    // The button is not part of the live region.
    expect(undo.closest("[role=status]")).toBeNull();
    fireEvent.click(undo);
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith(
      [{ column: "precio", range: { min: 450, max: 800 } }],
      {},
    ));
    expect(await screen.findByRole("button", { name: "Quitar filtro precio: 450 a 800" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Se restauró el filtro precio: 450 a 800.");
    expect(screen.queryByRole("button", { name: "Deshacer" })).not.toBeInTheDocument();
  });

  it("retires a plain announcement after a few seconds", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      render(<ExplorePhase
        dataset={dataset}
        datasetRevision={1}
        profileReady
        initialFilters={[{ column: "estado", values: ["FL"] }]}
      />);
      fireEvent.click(await screen.findByRole("button", { name: "Quitar filtro estado: FL" }));
      expect(screen.getByRole("status")).toHaveTextContent("Filtro quitado: estado: FL.");
      act(() => { vi.advanceTimersByTime(6500); });
      expect(screen.getByRole("status")).not.toHaveTextContent("Filtro quitado");
      expect(screen.getByRole("status")).toBeEmptyDOMElement();
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows only the announcement with «Deshacer» stuck to it, and keeps «Personalizar» out of that block", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    render(<ExplorePhase
      dataset={dataset}
      datasetRevision={1}
      profileReady
      initialFilters={[{ column: "precio", range: { min: 450, max: 800 } }]}
    />);
    fireEvent.click(await screen.findByRole("button", { name: "Personalizar" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Otra medida" }), { target: { value: "sum:metros" } });
    const undo = await screen.findByRole("button", { name: "Deshacer" });
    const block = undo.parentElement!;
    expect(block).toHaveClass("explore__message");
    expect(within(block).getByRole("status")).toHaveTextContent(/^Se quitó el filtro precio: 450 a 800 al cambiar la medida\.$/);
    expect(within(block).queryByText(/cumplen los filtros/)).not.toBeInTheDocument();
    expect(block).not.toContainElement(screen.getByRole("button", { name: "Personalizar" }));
    fireEvent.click(undo);
    // Back to the plain summary: no announcement with «Deshacer», so the count returns.
    expect(await screen.findByText(/de 8 cumplen los filtros/)).toHaveClass("visually-hidden");
  });

  it("offers «Deshacer» after «Quitar filtros» and restores the filters", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const filters = [{ column: "estado", values: ["FL"] }, { column: "precio", range: { min: 450, max: 800 } }];
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady initialFilters={filters} />);
    fireEvent.click(await screen.findByRole("button", { name: "Quitar filtros" }));
    expect(screen.getByRole("status")).toHaveTextContent("Filtros quitados.");
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], {}));
    fireEvent.click(await screen.findByRole("button", { name: "Deshacer" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith(filters, {}));
    expect(await screen.findByRole("button", { name: "Quitar filtro estado: FL" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Se restauraron los filtros.");
    expect(screen.queryByRole("button", { name: "Deshacer" })).not.toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Personalizar" })).toHaveFocus());
  });

  it("offers «Deshacer» after «Volver a lo automático» and restores charts, measure and filters", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(3));
    const filters = [{ column: "estado", values: ["FL"] }];
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady initialFilters={filters} />);
    fireEvent.click(await screen.findByRole("button", { name: "Personalizar" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Otra medida" }), { target: { value: "sum:metros" } });
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith(filters, { metric: { kind: "sum", column: "metros" }, measure: "metros" }));
    fireEvent.click(screen.getByRole("button", { name: "Volver a lo automático" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], {}));
    expect(screen.getByRole("status")).toHaveTextContent("Se volvió a lo automático y se quitaron los filtros.");
    fireEvent.click(await screen.findByRole("button", { name: "Deshacer" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith(filters, { metric: { kind: "sum", column: "metros" }, measure: "metros" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Se restauró lo que habías elegido.");
  });

  it("while the keyboard focus is inside a chart the reading follows it, and the pointer only leads without focus", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    const { container } = render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    const first = await screen.findByRole("button", { name: /precio de 100 a 450/ });
    const second = screen.getByRole("button", { name: /precio de 450 a 800/ });
    const reading = () => container.querySelectorAll(".explore__reading")[1]!.textContent;
    act(() => first.focus());
    expect(reading()).toBe("precio de 100 a 450: 4 filas");
    fireEvent.pointerOver(second);
    expect(reading()).toBe("precio de 100 a 450: 4 filas");
    fireEvent.pointerLeave(second.closest(".explore__scroll")!);
    expect(reading()).toBe("precio de 100 a 450: 4 filas");
    act(() => (document.activeElement as HTMLElement).blur());
    fireEvent.pointerOver(second);
    expect(reading()).toBe("precio de 450 a 800: 4 filas");
    // A click leaves the focus on the column but must not freeze the reading on it.
    fireEvent.pointerDown(first);
    act(() => first.focus());
    fireEvent.pointerOver(second);
    expect(reading()).toBe("precio de 450 a 800: 4 filas");
  });

  it("shows the scroll hint only when the columns overflow", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    await screen.findByRole("region", { name: "Filas por estado" });
    expect(screen.queryByText(/Desliza para ver/)).not.toBeInTheDocument();
  });

  it("explains the scroll when the columns do not fit", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(panel(8));
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(400);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(200);
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    expect(await screen.findByText("Desliza para ver todos los tramos.")).toBeInTheDocument();
    expect(screen.getByText("Desliza para ver todos los periodos.")).toBeInTheDocument();
  });

  const money = (): ExplorePanel => ({
    ...panel(8),
    metric: { kind: "sum", column: "precio" },
    kpis: [
      { kind: "sum", column: "precio", value: 53851941, ignoredCount: 0, change: "feb 2025: -7 % vs ene" },
      { kind: "count", column: null, value: 8 },
      { kind: "mean", column: "precio", value: 4487.66, ignoredCount: 0 },
    ],
    categories: [{
      column: "estado",
      bars: [{ value: "CA", count: 3, amount: 600.5 }, { value: "FL", count: 3, amount: 300 }, { value: null, count: 1 }],
      otherCount: 1,
      otherAmount: 99.5,
      distinctCount: 4,
    }],
    trend: { column: "fecha", granularity: "month", points: [
      { period: "2025-01", count: 2, amount: 400 }, { period: "2025-03", count: 6, amount: 600 },
    ] },
  });

  it("adds up the measure in the figures, the trend and the bars", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(money());
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    const chart = await screen.findByRole("region", { name: "Suma de precio por estado" });
    expect(within(chart).getAllByRole("button").map((bar) => bar.getAttribute("aria-label")).slice(0, 3)).toEqual([
      "CA: 600,5 (3 filas)", "FL: 300 (3 filas)", "nulo: sin números (1 fila)",
    ]);
    expect(within(chart).getByText("60 %")).toBeInTheDocument();
    expect(within(chart).getByText(/Otro 1 valor: 99,5 \(1 fila\)/)).toBeInTheDocument();
    expect(screen.getByText("Total de precio").closest("div")).toHaveTextContent("53.851.941feb 2025: -7 % vs ene");
    expect(screen.getByText("estado con más precio").closest("div")).toHaveTextContent("CA60 % del total");

    // February has no rows: it keeps its place, with nothing added up.
    const trend = screen.getByRole("region", { name: "Suma de precio en el tiempo por fecha" });
    expect(within(trend).getAllByRole("button").map((point) => point.getAttribute("aria-label"))).toEqual([
      "ene 2025: 400 (2 filas)", "feb 2025: 0 (0 filas)", "mar 2025: 600 (6 filas)",
    ]);
    expect(within(trend).getByText(/El periodo más alto es mar 2025, con 600/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Suma de precio" })).toHaveAttribute("aria-pressed", "true");
  });

  it("says what in the data can make the figures mislead, and where to fix it", async () => {
    const extreme = { kind: "extremes", column: "precio", count: 1, average: false, value: 9e6, usual: 900, figure: 10e6, without: 1e6, key: null } as const;
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({ ...money(), checks: [extreme] });
    const onGoToPrepare = vi.fn();
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady onGoToPrepare={onGoToPrepare} />);
    const notice = (await screen.findByText("1 aviso sobre los datos")).closest("details")!;
    // One line until the person opens it.
    expect(notice).not.toHaveAttribute("open");
    expect(notice).toHaveTextContent("precio: un valor muy por encima de lo normal: 9.000.000");
    fireEvent.click(within(notice).getByText("Corregir en Limpiar"));
    expect(onGoToPrepare).toHaveBeenCalledOnce();
    getPanel.mockResolvedValue({ ...money(), checks: [] });
    fireEvent.click(screen.getByRole("button", { name: "Número de filas" }));
    expect(await screen.findByText("Datos revisados: nada raro en lo que se mide.")).toBeInTheDocument();
  });

  it("goes from the measure to the rows and back without losing it", async () => {
    const getPanel = vi.spyOn(bridge, "getExplorePanel").mockImplementation((_filters, layout) =>
      Promise.resolve(layout?.metric?.kind === "rows" ? panel(8) : money()));
    render(<ExplorePhase dataset={dataset} datasetRevision={1} profileReady />);
    fireEvent.click(await screen.findByRole("button", { name: "Número de filas" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { metric: { kind: "rows" }, measure: "precio" }));
    expect(await screen.findByRole("region", { name: "Filas por estado" })).toBeInTheDocument();
    // Asking another question is not choosing the charts.
    expect(screen.getByText(/Columnia eligió estos gráficos/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Suma de precio" }));
    await waitFor(() => expect(getPanel).toHaveBeenLastCalledWith([], { metric: { kind: "sum", column: "precio" }, measure: "precio" }));
  });

  it("hands what it shows to the Power BI report, without a measure that is still text", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue(money());
    const onCreateReport = vi.fn();
    const typed = (dataType: string) => ({ ...dataset, columns: [{ name: "precio", dataType }] });
    const view = render(<ExplorePhase dataset={typed("Float64")} datasetRevision={1} profileReady onCreateReport={onCreateReport} />);
    fireEvent.click(await screen.findByRole("button", { name: "Crear informe de Power BI" }));
    expect(onCreateReport).toHaveBeenLastCalledWith({ metric: { kind: "sum", column: "precio" }, date: "fecha", categories: ["estado"] });
    view.rerender(<ExplorePhase dataset={typed("String")} datasetRevision={1} profileReady onCreateReport={onCreateReport} />);
    fireEvent.click(screen.getByRole("button", { name: "Crear informe de Power BI" }));
    expect(onCreateReport).toHaveBeenLastCalledWith({ date: "fecha", categories: ["estado"] });
    expect(screen.queryByText(/El informe usa todas las filas/)).not.toBeInTheDocument();
  });
});

describe("cifras de la medida", () => {
  const sum = { kind: "sum", column: "x" } as const;
  it("no reparte en partes los promedios ni las cifras negativas", () => {
    const chart = { column: "c", bars: [{ value: "a", count: 1, amount: 5 }, { value: "b", count: 1, amount: -2 }], otherCount: 0, distinctCount: 2 };
    expect(wholeOf(chart, sum)).toBeNull();
    expect(wholeOf({ ...chart, bars: chart.bars.slice(0, 1) }, sum)).toBe(5);
    expect(wholeOf(chart, { kind: "average", column: "x" })).toBeNull();
    expect(leadingBar(chart, sum)).toEqual({ value: "a", share: null });
    // A tie has no leader.
    expect(leadingBar({ ...chart, bars: [{ value: "a", count: 2 }, { value: "b", count: 2 }] }, { kind: "rows" })).toBeNull();
  });

  it("rellena los periodos vacíos: cero al sumar, hueco al promediar", () => {
    const points = [{ period: "2024-12-30", count: 1, amount: 4 }, { period: "2025-01-02", count: 1, amount: 6 }];
    expect(filledPeriods(points, sum).map((point) => [point.period, point.amount])).toEqual([
      ["2024-12-30", 4], ["2024-12-31", 0], ["2025-01-01", 0], ["2025-01-02", 6],
    ]);
    expect(filledPeriods(points, { kind: "average", column: "x" })[1]).toEqual({ period: "2024-12-31", count: 0 });
    expect(filledPeriods([{ period: "2023", count: 1 }, { period: "2025", count: 1 }], { kind: "rows" })).toHaveLength(3);
  });

  it("escribe cifras cortas en el eje, periodos en palabras y la medida como opción", () => {
    expect([5_300_000, 12_000, 950.5, -2_000_000].map(compactAmount)).toEqual(["5,3 M", "12 mil", "951", "-2 M"]);
    expect(["2025", "2025-07", "2025-07-09"].map(periodLabel)).toEqual(["2025", "jul 2025", "9 jul 2025"]);
    expect(metricFromKey(metricKey({ kind: "average", column: "a:b" }))).toEqual({ kind: "average", column: "a:b" });
    expect(trendScale([5, null, -5]).ticks).toEqual([-5, -2.5, 0, 2.5, 5]);
    expect(trendScale([5_354_138, 3_700_000]).ticks).toEqual([0, 2_000_000, 4_000_000, 6_000_000]);
    expect(trendScale([0]).upper).toBeGreaterThan(0);
    expect(percentOf(1, 1000)).toBe("<1 %");
  });
});

describe("measures, notes and years", () => {
  it("shows the six most important measures and the rest after «Ver todas»", async () => {
    const columns = ["a", "b", "c", "d", "e", "f", "g"];
    const metrics = columns.flatMap((column) => [
      { kind: "sum", column } as const,
      { kind: "average", column } as const,
    ]);
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(8),
      metric: { kind: "sum", column: "a" },
      options: { ...panel(8).options, measures: columns, metrics },
    });
    render(<ExplorePhase dataset={dataset} datasetRevision={0} profileReady />);
    const more = await screen.findByRole("button", { name: "Ver todas (14)" });
    const offered = () => within(screen.getByRole("combobox", { name: "Otra medida" })).getAllByRole("option").map((option) => option.textContent);
    expect(offered()).toEqual(["Número de filas", "Suma de a", "Suma de b", "Suma de c", "Suma de d", "Suma de e", "Suma de f"]);
    fireEvent.click(more);
    expect(offered()).toHaveLength(15);
    expect(screen.getByRole("button", { name: "Ver menos" })).toHaveAttribute("aria-expanded", "true");
  });

  it("warns under the trend and writes years without separator", async () => {
    vi.spyOn(bridge, "getExplorePanel").mockResolvedValue({
      ...panel(8),
      kpis: [{ kind: "count", column: null, value: 8 }, { kind: "median", column: "release_year", value: 2017, year: true }],
      trend: { ...panel(8).trend!, notes: ["Sin fecha: 98 % de las filas"] },
    });
    render(<ExplorePhase dataset={dataset} datasetRevision={0} profileReady />);
    expect(await screen.findByText("Sin fecha: 98 % de las filas")).toBeInTheDocument();
    expect(screen.getByText("2017")).toBeInTheDocument();
  });

  it("finds the leader when the bars are in their own order", () => {
    const chart = { column: "Mes", bars: [{ value: "1", count: 2 }, { value: "2", count: 6 }], otherCount: 0, distinctCount: 2 };
    expect(leadingBar(chart, { kind: "rows" })).toEqual({ value: "2", share: "75 %" });
  });
});
