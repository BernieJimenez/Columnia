import type { ReportDesign, ReportMetric, ReportPoint, ReportTemplate } from "../../bridge";
import { formatNumber } from "../explore/exploreModel";

export const REPORT_TEMPLATES: ReadonlyArray<{ id: ReportTemplate; label: string; description: string }> = [
  { id: "summary", label: "Resumen", description: "Cifras clave arriba y dos gráficos debajo." },
  { id: "evolution", label: "Evolución en el tiempo", description: "Una línea grande por fecha y comparación entre periodos." },
  { id: "categories", label: "Comparar categorías", description: "Barras de mayor a menor, con filtros al lado." },
  { id: "detail", label: "Tabla de detalle", description: "Filtros arriba y todas las filas en una tabla." },
];

export function metricLabel(metric: ReportMetric): string {
  if (metric.kind === "rows") return "Número de filas";
  return metric.kind === "sum" ? `Suma de ${metric.column}` : `Promedio de ${metric.column}`;
}

/** «Resumen · Suma de total», as Entregar names the chosen design. */
export function designLabel(design: ReportDesign): string {
  const template = REPORT_TEMPLATES.find((item) => item.id === design.template)?.label ?? "";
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
export function reportNumber(value: number | null): string {
  return value === null ? "(En blanco)" : formatNumber(value, 2);
}

/** The chart in one sentence, for whoever cannot see the line. */
export function lineSummary(items: ReportPoint[]): string {
  const first = items[0];
  const last = items.at(-1);
  if (!first || !last) return "Sin datos con fecha.";
  const point = (item: ReportPoint) => `${pointLabel(item.label, true)}: ${reportNumber(item.value)}`;
  if (items.length === 1) return `${point(first)}.`;
  const highest = items.reduce((best, item) => item.value > best.value ? item : best);
  const lowest = items.reduce((best, item) => item.value < best.value ? item : best);
  return `Desde ${point(first)} hasta ${point(last)}. Máximo, ${point(highest)}. Mínimo, ${point(lowest)}.`;
}

/** Points of the line in a 100 by 100 box whose vertical axis includes zero. */
export function linePoints(items: ReportPoint[]): { points: string; top: number; bottom: number } {
  const values = items.map((item) => item.value);
  const top = Math.max(0, ...values);
  const bottom = Math.min(0, ...values);
  const span = top - bottom || 1;
  const step = items.length > 1 ? 100 / (items.length - 1) : 0;
  const points = items
    .map((item, index) => `${(items.length > 1 ? index * step : 50).toFixed(2)},${((top - item.value) / span * 100).toFixed(2)}`)
    .join(" ");
  return { points, top, bottom };
}
