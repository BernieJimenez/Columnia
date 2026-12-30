import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as bridge from "../../bridge";
import type { ReportDesign, ReportPreview, ReportRequest, ReportVisual } from "../../bridge";
import { ReportDesigner } from "./ReportDesigner";
import { axisTicks, chartFigure, designLabel, intensity, linePoints, lineSummary, pointLabel, reportNumber, secondLine, spreadIndexes } from "./reportModel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const design: ReportDesign = {
  template: "summary",
  metric: { kind: "sum", column: "total" },
  date: "fecha",
  categories: ["ciudad"],
  otherMetrics: [],
  tableColumns: ["ciudad", "total"],
  title: null,
  palette: "green",
};

const box = { x: 0, y: 0, width: 400, height: 300, subtitle: null, notes: [], column: null, edits: [] };
const exact = { unit: 1, decimals: 0 };
const visuals: ReportVisual[] = [
  { ...box, id: "v0", edits: ["title"], title: "Resumen", subtitle: "Total por mes y ciudad", content: { kind: "header" } },
  { ...box, id: "v1", title: "Filas", subtitle: "Número de filas", content: { kind: "card", value: 12000, format: exact, change: "dic 2025: +12 % vs nov", main: false } },
  { ...box, id: "v2", column: "ciudad", edits: ["category", "metric"], title: "Total por ciudad", subtitle: "Suma, de mayor a menor", content: { kind: "bars", items: [{ label: "Cali", value: 30 }, { label: null, value: -15 }], moreCount: 4, lowest: -60, even: false, format: exact } },
  { ...box, id: "v3", title: "Total por trimestre", content: { kind: "columns", items: [{ label: "2025 T1", value: 7.5 }], format: { unit: 1, decimals: 2 } } },
  { ...box, id: "v4", edits: ["date", "metric"], title: "Total por mes", content: { kind: "line", items: [{ label: "2025-01", value: 10 }, { label: "2025-02", value: 40 }, { label: "2025-03", value: 20 }], even: false, format: exact } },
  { ...box, id: "v5", title: "Ciudad", content: { kind: "slicer", values: [null, "Cali"], moreCount: 1 } },
  { ...box, id: "v6", title: "Zona", height: 88, content: { kind: "slicer", values: ["A"], moreCount: 0 } },
  { ...box, id: "v7", title: "Detalle", content: { kind: "table", columns: ["ciudad", "total"], numeric: [false, true], rows: [["Cali", "30"], [null, "2.55"]] } },
  { ...box, id: "v8", title: "Vacío", content: { kind: "bars", items: [], moreCount: 0, lowest: 0, even: false, format: exact } },
  { ...box, id: "v9", title: "Total por canal", content: { kind: "share", items: [{ label: "Tienda", value: 60 }, { label: "Web", value: 30 }, { label: null, value: 10 }] } },
  { ...box, id: "v10", title: "Total por año", content: { kind: "columns", items: Array.from({ length: 12 }, (_, index) => ({ label: `${2010 + index}`, value: 20_000 + index })), format: { unit: 1_000, decimals: 0 } } },
];

const palettes: ReportPreview["options"]["palettes"] = [
  { id: "green", high: "#0b6b5d", low: "#7fc0b3", main: "#008672", desk: "#eef3f1", edge: "#dbe5e1", series: ["#008672"] },
  { id: "blue", high: "#1f4e8c", low: "#9dbce4", main: "#3b74c9", desk: "#eef2f8", edge: "#d9e2ee", series: ["#3b74c9"] },
];
const options = { measures: ["total", "edad"], metrics: [{ kind: "sum" as const, column: "total" }, { kind: "average" as const, column: "total" }, { kind: "average" as const, column: "edad" }], dates: ["fecha", "alta"], categories: ["ciudad", "zona", "canal"], textDates: [], textNumbers: [], palettes };

/** Answers like the engine: the choices made, over the automatic ones. */
function answer(request: ReportRequest): ReportPreview {
  return {
    design: {
      ...design,
      template: request.template,
      metric: request.metric ?? design.metric,
      date: request.date ?? design.date,
      categories: request.categories ?? design.categories,
    },
    width: 1280,
    height: 720,
    visuals,
    unavailable: null, checks: [],
    leftOut: ["id", "correo"],
    locale: "es-ES",
    options,
  };
}

// jsdom does not name a figure by its caption, as browsers do.
const figure = (title: string) => screen.getByText(title, { selector: "figcaption strong" }).closest("figure")!;
const findFigure = async (title: string) => (await screen.findByText(title, { selector: "figcaption strong" })).closest("figure")!;

function open(current: ReportDesign | null = null) {
  const onUse = vi.fn();
  const onClose = vi.fn();
  render(<ReportDesigner design={current} onUse={onUse} onClose={onClose} />);
  return { onUse, onClose };
}

describe("ReportDesigner", () => {
  it("enseña los promedios casi iguales en una tabla, con los números en español", async () => {
    const even: ReportVisual[] = [
      { ...box, id: "v1", title: "Uso de CPU promedio", notes: [{ kind: "range", before: "De", from: 0, to: 1000, decimals: 0 }], content: { kind: "card", value: 49.96, format: { unit: 1, decimals: 2 }, change: null, main: true } },
      { ...box, id: "v2", title: "Uso de CPU promedio por mes", content: { kind: "line", items: [{ label: "2025-01", value: 50 }, { label: "2025-02", value: 49.9 }], even: true, format: { unit: 1, decimals: 2 } } },
      {
        ...box, id: "v3", title: "Por prioridad", notes: [{ kind: "text", text: "Sin este dato: 10 % de las filas" }],
        content: { kind: "breakdown", columns: ["Prioridad", "% de filas", "Uso de CPU"], rows: [{ label: "alta", share: 0.6, values: [49.96] }, { label: "baja", share: 0.4, values: [null] }], moreCount: 2, formats: [{ unit: 1, decimals: 2 }] },
      },
    ];
    vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => ({ ...answer(request), visuals: even, locale: "es-DO" }));
    open();

    const card = await findFigure("Uso de CPU promedio");
    expect(card).toHaveAttribute("data-main");
    expect(within(card).getByText("De 0 a 1.000")).toBeInTheDocument();
    expect(within(card).getByText("49,96")).toBeInTheDocument();
    // A level line with its points and a scale without idle decimals, not a block.
    const line = figure("Uso de CPU promedio por mes");
    expect(line.querySelector("polygon")).toBeNull();
    expect(line.querySelectorAll("svg path")).toHaveLength(2);
    expect(within(line).getByText("60")).toBeInTheDocument();
    const table = within(figure("Por prioridad"));
    expect(table.getByText("Sin este dato: 10 % de las filas")).toBeInTheDocument();
    expect(table.getAllByRole("columnheader").map((cell) => cell.textContent)).toEqual(["Prioridad", "% de filas", "Uso de CPU"]);
    expect(table.getAllByRole("row").slice(1).map((row) => row.textContent)).toEqual(["alta60 %49,96", "baja40 %"]);
    expect(table.getByText("Y 2 más en Power BI")).toBeInTheDocument();
  });

  it("une en una línea cómo se calcula y lo que dicen los datos", () => {
    const notes = [{ kind: "range", before: "Casi igual: de", from: 49.94, to: 50.01, decimals: 2 }, { kind: "text", text: "Sin este dato: 3 % de las filas" }] as const;
    expect(secondLine("Promedio, de mayor a menor", [...notes], "es-ES")).toBe("Promedio, de mayor a menor · Casi igual: de 49,94 a 50,01 · Sin este dato: 3 % de las filas");
    expect(secondLine(null, [], "es-ES")).toBeNull();
  });

  it("propone el Resumen, dibuja los datos y entrega el diseño que se ve", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => answer(request));
    const { onUse, onClose } = open();
    const use = screen.getByRole("button", { name: "Usar este diseño" });
    expect(use).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(use);
    expect(onUse).not.toHaveBeenCalled();

    expect(await findFigure("Filas")).toHaveTextContent(reportNumber(12000));
    expect(preview).toHaveBeenCalledWith({ template: "summary" });
    const bars = figure("Total por ciudad");
    expect(within(bars).getAllByRole("listitem")[1]).toHaveTextContent("(En blanco)-15");
    expect(bars).toHaveTextContent("Y 4 más en Power BI");
    expect(screen.getByRole("img", { name: /^Desde ene 2025: 10 hasta mar 2025: 20\. Máximo, feb 2025: 40/ })).toBeInTheDocument();
    expect(figure("Ciudad")).toHaveTextContent("Y 1 más en Power BI");
    expect(figure("Zona")).toHaveTextContent("Todas");
    expect(figure("Vacío")).toHaveTextContent("Sin datos");
    // What does not fit is said, so nobody takes the page for every column.
    expect(screen.getByText(/^No salen en la página: id, correo\./)).toBeInTheDocument();
    expect(within(figure("Detalle")).getAllByRole("row")).toHaveLength(3);
    expect(within(figure("Detalle")).getByRole("columnheader", { name: "total" })).toHaveClass("report-table__number");
    expect(within(figure("Detalle")).getByRole("cell", { name: "2,55" })).toBeInTheDocument();
    // The short name says what is shown; the line below, how it is calculated.
    expect(bars).toHaveTextContent("Total por ciudadSuma, de mayor a menor");
    expect(within(figure("Total por canal")).getAllByRole("listitem").map((part) => part.textContent)).toEqual(["Tienda60 %", "Web30 %", "(En blanco)10 %"]);
    // Few columns carry their figure; many are read against a scale.
    expect(figure("Total por trimestre")).toHaveTextContent("7,50");
    expect(figure("Total por año")).toHaveTextContent("20 mil");

    fireEvent.click(use);
    expect(onUse).toHaveBeenCalledWith(design);
    fireEvent.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("cambia la medida, la fecha y las columnas, y las conserva al cambiar de variante", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => answer(request));
    open();
    const metric = await screen.findByLabelText("Qué medir");
    fireEvent.change(metric, { target: { value: JSON.stringify({ kind: "average", column: "edad" }) } });
    await waitFor(() => expect(metric).toHaveDisplayValue("Promedio de edad"));
    fireEvent.change(screen.getByLabelText("Fecha"), { target: { value: "alta" } });
    await waitFor(() => expect(screen.getByLabelText("Fecha")).toHaveValue("alta"));
    // The second list leaves out the column already chosen.
    const second = screen.getByLabelText("Y también por");
    expect(within(second).queryByRole("option", { name: "ciudad" })).not.toBeInTheDocument();
    fireEvent.change(second, { target: { value: "zona" } });
    await waitFor(() => expect(screen.getByLabelText("Y también por")).toHaveValue("zona"));
    fireEvent.change(screen.getByLabelText("Comparar por"), { target: { value: "" } });
    await waitFor(() => expect(screen.getByLabelText("Comparar por")).toHaveValue("zona"));

    fireEvent.click(screen.getByRole("radio", { name: /^Tabla de detalle/ }));
    expect(await screen.findByLabelText("Filtrar por")).toHaveValue("zona");
    expect(screen.queryByLabelText("Qué medir")).not.toBeInTheDocument();
    expect(preview).toHaveBeenLastCalledWith({
      template: "detail", metric: { kind: "average", column: "edad" }, date: "alta", categories: ["zona"],
    });
  });

  it("no pierde las categorías del Resumen al retocar una variante con menos huecos", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => answer(request));
    open({ ...design, categories: ["ciudad", "zona", "canal"] });
    await findFigure("Filas");
    fireEvent.click(screen.getByRole("radio", { name: /^Comparar categorías/ }));
    await waitFor(() => expect(screen.queryByLabelText("Tercera columna")).not.toBeInTheDocument());
    // «canal» was out of sight in third place: it moves up and is not repeated.
    fireEvent.change(screen.getByLabelText("Comparar por"), { target: { value: "canal" } });
    fireEvent.click(screen.getByRole("radio", { name: /^Resumen/ }));
    await waitFor(() => expect(preview).toHaveBeenLastCalledWith(expect.objectContaining({ template: "summary", categories: ["canal", "zona"] })));
    fireEvent.change(screen.getByLabelText("Tercera columna"), { target: { value: "ciudad" } });
    // Evolución has one place: leaving it empty does not bring in a hidden column.
    fireEvent.click(screen.getByRole("radio", { name: /^Evolución/ }));
    fireEvent.change(screen.getByLabelText("Comparar por"), { target: { value: "" } });
    await waitFor(() => expect(preview).toHaveBeenLastCalledWith(expect.objectContaining({ template: "evolution", categories: [] })));
  });

  it("explica qué le falta a una variante y no deja usarla", async () => {
    vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => ({
      ...answer(request),
      visuals: [],
      unavailable: "Esta variante necesita una columna de fecha con datos.",
      options: { ...options, dates: [], textDates: ["fecha"], textNumbers: ["total", "edad"] },
    }));
    const { onUse } = open({ ...design, template: "evolution", date: null });
    expect(await screen.findByText("Esta variante necesita una columna de fecha con datos.")).toBeInTheDocument();
    expect(screen.getByText(/^fecha, total y edad están guardadas como texto\. Para usarlas como fecha o número/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Usar este diseño" }));
    expect(onUse).not.toHaveBeenCalled();
  });

  it("pone el título y el color en la página sin volver a calcularla", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => answer(request));
    const { onUse, onClose } = open();
    expect(await findFigure("Filas")).toHaveTextContent("dic 2025: +12 % vs nov");
    fireEvent.click(screen.getByRole("button", { name: "Cambiar «Resumen»" }));
    const field = screen.getByLabelText("Título del informe");
    expect(field).toHaveFocus();
    fireEvent.change(field, { target: { value: "  Ventas   2026 " } });
    fireEvent.submit(field);
    expect(screen.queryByLabelText("Título del informe")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cambiar «Ventas 2026»" })).toHaveFocus();

    fireEvent.click(screen.getByRole("radio", { name: "Azul" }));
    expect(figure("Filas").closest(".report-page")).toHaveStyle({ "--report-high": "#1f4e8c" });
    expect(preview).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Usar este diseño" }));
    expect(onUse).toHaveBeenCalledWith({ ...design, title: "Ventas 2026", palette: "blue" });
    expect(onClose).not.toHaveBeenCalled();
  });

  it("cambia y quita un gráfico pulsándolo, y Escape solo cierra sus opciones", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => {
      const next = answer(request);
      // The engine draws the chart of the category asked for.
      return { ...next, visuals: visuals.map((visual) => visual.column === null ? visual : { ...visual, column: next.design.categories[0] ?? null, edits: next.design.categories.length ? visual.edits : [] }) };
    });
    const { onClose } = open();
    fireEvent.click(await findFigure("Total por ciudad"));
    const editor = () => screen.getByRole("form", { name: "Cambiar «Total por ciudad»" });
    fireEvent.change(within(editor()).getByLabelText("Columna"), { target: { value: "zona" } });
    await waitFor(() => expect(within(editor()).getByLabelText("Columna")).toHaveValue("zona"));
    expect(screen.getByLabelText("Comparar por")).toHaveValue("zona");
    fireEvent.change(within(editor()).getByLabelText("Medida de la página"), { target: { value: JSON.stringify({ kind: "average", column: "edad" }) } });
    await waitFor(() => expect(preview).toHaveBeenLastCalledWith({ template: "summary", categories: ["zona"], metric: { kind: "average", column: "edad" } }));

    fireEvent.keyDown(within(editor()).getByLabelText("Columna"), { key: "Escape" });
    expect(screen.queryByRole("form", { name: /^Cambiar/ })).not.toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
    // A press elsewhere closes it too.
    fireEvent.click(figure("Total por mes"));
    expect(screen.getByLabelText("Columna de fecha")).toHaveValue("fecha");
    fireEvent.pointerDown(document.body);
    expect(screen.queryByLabelText("Columna de fecha")).not.toBeInTheDocument();
    // Nothing to choose on a figure of the page's own.
    fireEvent.click(figure("Filas"));
    expect(screen.queryByRole("form", { name: /^Cambiar/ })).not.toBeInTheDocument();

    fireEvent.click(figure("Total por ciudad"));
    fireEvent.click(within(editor()).getByRole("button", { name: "Quitar" }));
    await waitFor(() => expect(preview).toHaveBeenLastCalledWith(expect.objectContaining({ categories: [] })));
    expect(screen.getByRole("region", { name: "Vista previa" })).toHaveFocus();
  });

  it("habla en singular de una sola columna guardada como texto", async () => {
    vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => ({ ...answer(request), options: { ...options, textDates: ["alta"] } }));
    open();
    expect(await screen.findByText("alta está guardada como texto. Para usarla como fecha o número, cambia su tipo en Limpiar.")).toBeInTheDocument();
  });

  it("deja reintentar tras un error e ignora una respuesta atrasada", async () => {
    let late: (value: ReportPreview) => void = () => undefined;
    const preview = vi.spyOn(bridge, "getReportPreview")
      .mockRejectedValueOnce(new Error("La fuente cambió."))
      .mockImplementationOnce(() => new Promise((resolve) => { late = resolve; }))
      .mockImplementation(async (request) => answer(request));
    open();
    expect(await screen.findByRole("alert")).toHaveTextContent("La fuente cambió.");
    fireEvent.click(screen.getByRole("button", { name: "Reintentar" }));
    fireEvent.click(screen.getByRole("radio", { name: /^Comparar categorías/ }));
    expect(await screen.findByLabelText("Comparar por")).toHaveValue("ciudad");
    late({ ...answer({ template: "summary" }), visuals: [] });
    await waitFor(() => expect(figure("Filas")).toBeInTheDocument());
    expect(preview).toHaveBeenCalledTimes(3);
  });
});

describe("reportModel", () => {
  it("nombra el diseño y los valores como la página", () => {
    expect(designLabel(design)).toBe("Resumen · Suma de total");
    expect(designLabel({ ...design, metric: { kind: "rows" } })).toBe("Resumen · Número de filas");
    expect(designLabel({ ...design, template: "detail" })).toBe("Tabla de detalle");
    expect(designLabel({ ...design, title: "Ventas 2026" })).toBe("Ventas 2026 · Suma de total");
    expect(pointLabel("2025-01", false)).toBe("2025-01");
    expect(pointLabel("2025-01-08", true)).toBe("2025-01-08");
    expect(reportNumber(null)).toBe("(En blanco)");
  });

  it("escribe las cifras como Power BI: enteras, en miles o en millones", () => {
    expect(chartFigure(1234.5, { unit: 1, decimals: 2 })).toBe("1.234,50");
    expect(chartFigure(591_200, { unit: 1_000, decimals: 0 })).toBe("591 mil");
    expect(chartFigure(-12_400_000, { unit: 1_000_000, decimals: 0 })).toBe("-12 mill.");
    expect(chartFigure(null, { unit: 1, decimals: 0 })).toBe("(En blanco)");
    expect(intensity(30, 10, 50)).toBe(0.5);
    expect(intensity(7, 7, 7)).toBe(1);
  });

  it("la escala usa valores redondos, incluye el cero y abarca todos los datos", () => {
    const of = (...values: number[]) => axisTicks(values.map((value) => ({ label: null, value })));
    expect(of(282_019, 120_000)).toEqual([300_000, 200_000, 100_000, 0]);
    expect(of(-4)).toEqual([0, -1, -2, -3, -4]);
    expect(of(9, -3)).toEqual([10, 5, 0, -5]);
    expect(of()).toEqual([1, 0]);
    expect(of(0)).toEqual([1, 0]);
  });

  it("coloca los puntos entre los extremos de la escala y resume la línea", () => {
    expect(linePoints([{ label: "a", value: 10 }, { label: "b", value: 5 }], [10, 5, 0])).toEqual([{ x: 0, y: 0 }, { x: 100, y: 50 }]);
    expect(linePoints([{ label: "a", value: -4 }], [0, -2, -4])).toEqual([{ x: 50, y: 100 }]);
    expect(spreadIndexes(3, 5)).toEqual([0, 1, 2]);
    expect(spreadIndexes(24, 5)).toEqual([0, 6, 12, 17, 23]);
    expect(lineSummary([])).toBe("Sin datos con fecha.");
    expect(lineSummary([{ label: "2025", value: 3 }])).toBe("2025: 3.");
  });
});
