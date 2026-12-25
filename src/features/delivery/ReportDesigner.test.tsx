import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as bridge from "../../bridge";
import type { ReportDesign, ReportPreview, ReportRequest, ReportVisual } from "../../bridge";
import { ReportDesigner } from "./ReportDesigner";
import { designLabel, linePoints, lineSummary, pointLabel, reportNumber } from "./reportModel";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const design: ReportDesign = {
  template: "summary",
  metric: { kind: "sum", column: "total" },
  date: "fecha",
  categories: ["ciudad"],
  tableColumns: ["ciudad", "total"],
};

const box = { x: 0, y: 0, width: 400, height: 300 };
const visuals: ReportVisual[] = [
  { ...box, id: "v1", title: "Filas", content: { kind: "card", value: 12000 } },
  { ...box, id: "v2", title: "Suma de total por ciudad", content: { kind: "bars", items: [{ label: "Cali", value: 30 }, { label: null, value: -15 }], moreCount: 4 } },
  { ...box, id: "v3", title: "Suma de total por trimestre", content: { kind: "columns", items: [{ label: "2025 T1", value: 7.5 }], moreCount: 0 } },
  { ...box, id: "v4", title: "Suma de total por mes", content: { kind: "line", items: [{ label: "2025-01", value: 10 }, { label: "2025-02", value: 40 }, { label: "2025-03", value: 20 }] } },
  { ...box, id: "v5", title: "ciudad", content: { kind: "slicer", values: [null, "Cali"], moreCount: 1 } },
  { ...box, id: "v6", title: "zona", height: 88, content: { kind: "slicer", values: ["A"], moreCount: 0 } },
  { ...box, id: "v7", title: "Detalle", content: { kind: "table", columns: ["ciudad", "total"], rows: [["Cali", "30"], [null, "2"]] } },
  { ...box, id: "v8", title: "Vacío", content: { kind: "bars", items: [], moreCount: 0 } },
];

const options = { measures: ["total", "edad"], dates: ["fecha", "alta"], categories: ["ciudad", "zona", "canal"], textDates: [], textNumbers: [] };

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
    unavailable: null,
    options,
  };
}

// jsdom does not name a figure by its caption, as browsers do.
const figure = (title: string) => screen.getByText(title, { selector: "figcaption" }).closest("figure")!;
const findFigure = async (title: string) => (await screen.findByText(title, { selector: "figcaption" })).closest("figure")!;

function open(current: ReportDesign | null = null) {
  const onUse = vi.fn();
  const onClose = vi.fn();
  render(<ReportDesigner design={current} onUse={onUse} onClose={onClose} />);
  return { onUse, onClose };
}

describe("ReportDesigner", () => {
  it("propone el Resumen, dibuja los datos y entrega el diseño que se ve", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockImplementation(async (request) => answer(request));
    const { onUse, onClose } = open();
    const use = screen.getByRole("button", { name: "Usar este diseño" });
    expect(use).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(use);
    expect(onUse).not.toHaveBeenCalled();

    expect(await findFigure("Filas")).toHaveTextContent(reportNumber(12000));
    expect(preview).toHaveBeenCalledWith({ template: "summary" });
    const bars = figure("Suma de total por ciudad");
    expect(within(bars).getAllByRole("listitem")[1]).toHaveTextContent("(En blanco)-15");
    expect(bars).toHaveTextContent("Y 4 más en Power BI");
    expect(screen.getByRole("img", { name: /^Desde ene 2025: 10 hasta mar 2025: 20\. Máximo, feb 2025: 40/ })).toBeInTheDocument();
    expect(figure("ciudad")).toHaveTextContent("Y 1 más en Power BI");
    expect(figure("zona")).toHaveTextContent("Todas");
    expect(figure("Vacío")).toHaveTextContent("Sin datos");
    expect(within(figure("Detalle")).getAllByRole("row")).toHaveLength(3);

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
    expect(pointLabel("2025-01", false)).toBe("2025-01");
    expect(pointLabel("2025-01-08", true)).toBe("2025-01-08");
    expect(reportNumber(null)).toBe("(En blanco)");
  });

  it("la línea incluye el cero, también con un solo punto, negativos o sin datos", () => {
    expect(linePoints([{ label: "a", value: 10 }, { label: "b", value: 5 }])).toEqual({ points: "0.00,0.00 100.00,50.00", top: 10, bottom: 0 });
    expect(linePoints([{ label: "a", value: -4 }])).toEqual({ points: "50.00,100.00", top: 0, bottom: -4 });
    expect(linePoints([])).toEqual({ points: "", top: 0, bottom: 0 });
    expect(lineSummary([])).toBe("Sin datos con fecha.");
    expect(lineSummary([{ label: "2025", value: 3 }])).toBe("2025: 3.");
  });
});
