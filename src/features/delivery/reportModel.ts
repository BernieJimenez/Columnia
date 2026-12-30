import type { FigureFormat, ReportDesign, ReportMetric, ReportNote, ReportPalette, ReportPoint, ReportRequest, ReportTemplate } from "../../bridge";

export const REPORT_TEMPLATES: ReadonlyArray<{ id: ReportTemplate; label: string; description: string }> = [
  { id: "summary", label: "Resumen", description: "Todo lo importante en una sola página." },
  { id: "evolution", label: "Evolución en el tiempo", description: "Una línea grande por fecha y comparación entre periodos." },
  { id: "categories", label: "Comparar categorías", description: "Barras de mayor a menor, con filtros al lado." },
  { id: "detail", label: "Tabla de detalle", description: "Filtros arriba y todas las filas en una tabla." },
];

export const PALETTE_LABELS: Record<ReportPalette, string> = { green: "Verde", blue: "Azul", graphite: "Grafito", warm: "Cálido" };

/** The longest title the page holds beside its summary, as the engine cuts it. */
export const MAX_REPORT_TITLE = 40;

/** A title in one line; `null` when nothing was written. */
export function cleanTitle(text: string): string | null {
  return text.replace(/\s+/g, " ").trim().slice(0, MAX_REPORT_TITLE).trimEnd() || null;
}

export function metricLabel(metric: ReportMetric): string {
  if (metric.kind === "rows") return "Número de filas";
  return metric.kind === "sum" ? `Suma de ${metric.column}` : `Promedio de ${metric.column}`;
}

/** «Resumen · Suma de total», as Entregar names the chosen design. */
/** The question that draws this design again, with the data of now. */
export function reportRequest(design: ReportDesign): ReportRequest {
  return {
    template: design.template,
    metric: design.metric,
    ...(design.date === null ? {} : { date: design.date }),
    categories: design.categories,
  };
}

export function designLabel(design: ReportDesign): string {
  const template = design.title ?? REPORT_TEMPLATES.find((item) => item.id === design.template)?.label ?? "";
  // The detail page is a table: it measures nothing.
  return design.template === "detail" ? template : `${template} · ${metricLabel(design.metric)}`;
}

const MONTH = new Intl.DateTimeFormat("es-ES", { month: "short", year: "numeric", timeZone: "UTC" });

/** A category or period as the page shows it: «2025-01» reads «ene 2025». */
export function pointLabel(label: string | null, period: boolean): string {
  if (label === null) return "(En blanco)";
  if (period && /^\d{4}-\d{2}$/.test(label)) return MONTH.format(new Date(`${label}-01T00:00:00Z`));
  return label;
}

/** Whole numbers stay whole; the rest keep two decimals. */
export function reportNumber(value: number | null, locale = "es-ES"): string {
  return value === null ? "(En blanco)" : value.toLocaleString(locale, { maximumFractionDigits: 2, useGrouping: true });
}

/** A figure as the chart writes it, here and in Power BI: «591 mil». */
export function chartFigure(value: number | null, { unit, decimals }: FigureFormat, locale = "es-ES"): string {
  if (value === null) return "(En blanco)";
  const text = (value / unit).toLocaleString(locale, { minimumFractionDigits: decimals, maximumFractionDigits: decimals, useGrouping: true });
  return unit === 1 ? text : `${text} ${unit === 1_000 ? "mil" : "mill."}`;
}

/** The second line of a visual: how it is calculated and what the data say of it. */
export function secondLine(subtitle: string | null, notes: ReportNote[], locale: string): string | null {
  const texts = notes.map((note) => {
    if (note.kind === "text") return note.text;
    const figure = (value: number) => chartFigure(value, { unit: 1, decimals: note.decimals }, locale);
    return `${note.before} ${figure(note.from)} a ${figure(note.to)}`;
  });
  return [...(subtitle === null ? [] : [subtitle]), ...texts].join(" · ") || null;
}

/** Where a value falls between the smallest and the largest bar, for its colour. */
export function intensity(value: number, lowest: number, highest: number): number {
  return highest === lowest ? 1 : (value - lowest) / (highest - lowest);
}

/** Parts of a whole with their whole percentage. */
export function shares(items: ReportPoint[]): { item: ReportPoint; from: number; size: number; percent: string }[] {
  const total = items.reduce((sum, item) => sum + item.value, 0) || 1;
  let from = 0;
  return items.map((item) => {
    const size = item.value / total;
    const part = { item, from, size, percent: `${Math.round(size * 100)} %` };
    from += size;
    return part;
  });
}

/** The chart in one sentence, for whoever cannot see the line. */
export function lineSummary(items: ReportPoint[], locale = "es-ES"): string {
  const first = items[0];
  const last = items.at(-1);
  if (!first || !last) return "Sin datos con fecha.";
  const point = (item: ReportPoint) => `${pointLabel(item.label, true)}: ${reportNumber(item.value, locale)}`;
  if (items.length === 1) return `${point(first)}.`;
  const highest = items.reduce((best, item) => item.value > best.value ? item : best);
  const lowest = items.reduce((best, item) => item.value < best.value ? item : best);
  return `Desde ${point(first)} hasta ${point(last)}. Máximo, ${point(highest)}. Mínimo, ${point(lowest)}.`;
}

/** Round values for an axis that includes zero, from the top down. */
export function axisTicks(items: ReportPoint[]): number[] {
  const values = items.map((item) => item.value);
  const top = Math.max(0, ...values);
  const bottom = Math.min(0, ...values);
  const rough = (top - bottom) / 4 || 1;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = ([1, 2, 2.5, 5].find((size) => size * power >= rough) ?? 10) * power;
  const first = Math.floor(bottom / step);
  const last = Math.max(Math.ceil(top / step), first + 1);
  return Array.from({ length: last - first + 1 }, (_, index) => (last - index) * step);
}

/** Points of the line in a 100 by 100 box between the first and last tick. */
export function linePoints(items: ReportPoint[], ticks: number[]): { x: number; y: number }[] {
  const top = ticks[0] ?? 1;
  const span = top - (ticks.at(-1) ?? 0) || 1;
  return items.map((item, index) => ({
    x: items.length > 1 ? index / (items.length - 1) * 100 : 50,
    y: (top - item.value) / span * 100,
  }));
}

/** Up to `most` positions spread along the axis, always with both ends. */
export function spreadIndexes(length: number, most: number): number[] {
  if (length <= most) return Array.from({ length }, (_, index) => index);
  return Array.from({ length: most }, (_, index) => Math.round(index * (length - 1) / (most - 1)));
}
