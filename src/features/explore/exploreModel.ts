import type { ExploreCategoryChart, ExploreFilter, ExploreKpi, ExploreLayout, ExplorePanel, ExplorePoint, ReportMetric } from "../../bridge";
import { isDecimalType } from "../../dataTypes";
import { decimalText } from "../../format";
import { plural } from "../../plural";

export const MAX_CHARTS = 6;

/** «Cali» and «cali» are one bar, named by its most repeated spelling among the rows shown. */
function sameValue(left: string | null, right: string | null): boolean {
  return left === right || (left !== null && left.toLowerCase() === right?.toLowerCase());
}

/** One filter per column: several values for bars, one range for the histogram. */
export function toggleValue(filters: ExploreFilter[], column: string, value: string | null): ExploreFilter[] {
  const current = filters.find((filter) => filter.column === column);
  const others = filters.filter((filter) => filter.column !== column);
  const values = current?.values ?? [];
  const rest = values.filter((item) => !sameValue(item, value));
  const next = rest.length < values.length ? rest : [...values, value];
  return next.length === 0 ? others : [...others, { column, values: next }];
}

/** `lastBin` keeps the upper edge, as the histogram counts it there. */
export function toggleRange(
  filters: ExploreFilter[],
  column: string,
  min: number,
  max: number,
  lastBin = true,
): ExploreFilter[] {
  const current = filters.find((filter) => filter.column === column);
  const others = filters.filter((filter) => filter.column !== column);
  const same = current?.range?.min === min && current.range.max === max;
  const range = lastBin ? { min, max } : { min, max, exclusiveMax: true };
  return same ? others : [...others, { column, range }];
}

export function isValueSelected(filters: ExploreFilter[], column: string, value: string | null): boolean {
  return filters.some((filter) => filter.column === column && (filter.values ?? []).some((item) => sameValue(item, value)));
}

export function isRangeSelected(filters: ExploreFilter[], column: string, min: number, max: number): boolean {
  return filters.some((filter) => filter.column === column && filter.range?.min === min && filter.range.max === max);
}

/** One trend period at a time; a second click clears it. */
export function togglePeriod(filters: ExploreFilter[], column: string, period: string): ExploreFilter[] {
  const others = filters.filter((filter) => filter.column !== column);
  return isPeriodSelected(filters, column, period) ? others : [...others, { column, period }];
}

export function isPeriodSelected(filters: ExploreFilter[], column: string, period: string): boolean {
  return filters.some((filter) => filter.column === column && filter.period === period);
}

/** Adds or removes a bar chart, starting from the ones on screen. */
export function toggleChart(layout: ExploreLayout, shown: string[], column: string): ExploreLayout {
  const current = layout.categories ?? shown;
  const categories = current.includes(column)
    ? current.filter((item) => item !== column)
    : [...current, column].slice(0, MAX_CHARTS);
  return { ...layout, categories };
}

/** What of a layout chosen with other data these columns can still draw. */
export function offeredLayout(layout: ExploreLayout, options: ExplorePanel["options"]): ExploreLayout {
  const categories = layout.categories?.filter((column) => options.categories.includes(column));
  const expanded = layout.expanded?.filter((column) => options.categories.includes(column));
  const { metric, measure, date } = layout;
  return {
    // Without any of its charts, the choice says nothing: Columnia chooses again.
    ...(categories && (categories.length > 0 || layout.categories?.length === 0) ? { categories } : {}),
    ...(metric && (metric.kind === "rows" || options.measures.includes(metric.column)) ? { metric } : {}),
    ...(measure !== undefined && options.measures.includes(measure) ? { measure } : {}),
    ...(date !== undefined && options.dates.includes(date) ? { date } : {}),
    ...(expanded && expanded.length > 0 ? { expanded } : {}),
  };
}

/** «Ver todos» / «Ver menos» for one bar chart. */
export function toggleExpanded(layout: ExploreLayout, column: string): ExploreLayout {
  const current = layout.expanded ?? [];
  const expanded = current.includes(column) ? current.filter((item) => item !== column) : [...current, column];
  return { ...layout, expanded };
}

/**
 * Three to five axis marks at even, round steps (1, 2, 2.5 or 5 times a power
 * of ten). The axis is continuous: a mark that is not on a bin edge sits
 * proportionally inside its bin. `position` runs from 0 to 1 along the plot.
 */
export function axisTicks(bins: { lower: number; upper: number }[]): { value: number; position: number }[] {
  if (bins.length === 0) return [];
  const edges = [...bins.map((bin) => bin.lower), bins[bins.length - 1]!.upper];
  const first = edges[0]!;
  const end = edges[edges.length - 1]!;
  const span = end - first;
  const positionOf = (value: number) => {
    const at = edges.findIndex((edge, index) => index > 0 && value <= edge);
    const index = Math.max(0, at - 1);
    const lower = edges[index]!;
    const width = edges[index + 1]! - lower;
    return (index + (width > 0 ? (value - lower) / width : 0)) / bins.length;
  };
  const endsOnly = () => [{ value: first, position: 0 }, ...(span > 0 ? [{ value: end, position: 1 }] : [])];
  if (!(span > 0)) return endsOnly();
  const magnitude = Math.floor(Math.log10(span));
  for (let exponent = magnitude - 2; exponent <= magnitude + 1; exponent += 1) {
    for (const factor of [1, 2, 2.5, 5]) {
      const step = factor * 10 ** exponent;
      const from = Math.ceil(first / step - 1e-9);
      const to = Math.floor(end / step + 1e-9);
      const count = to - from + 1;
      if (count > 5) continue;
      if (count < 3) return endsOnly();
      const marks: { value: number; position: number }[] = [];
      for (let k = from; k <= to; k += 1) {
        const value = Number((k * step).toPrecision(12));
        marks.push({ value, position: positionOf(value) });
      }
      return marks;
    }
  }
  return endsOnly();
}

/** With the type of its column, a decimal reads as the screen writes them: «0,105», and «2» for 2.0. */
export function valueLabel(value: string | null, dataType = ""): string {
  if (value === null) return "nulo";
  return isDecimalType(dataType) ? decimalText(value).replace(/,0$/, "") : value;
}

export function formatNumber(value: number, fractionDigits = 0, useGrouping = true): string {
  return value.toLocaleString("es-ES", { maximumFractionDigits: fractionDigits, useGrouping });
}

/** TXT-06: whole numbers between 1000 and 2999 read as years, written as such. */
function looksLikeYears(lower: number, upper: number): boolean {
  return Number.isInteger(lower) && Number.isInteger(upper) && lower >= 1000 && upper <= 2999;
}

/** One histogram bin: «1925–1929» for whole-number bins, «1,5–3,2» otherwise. */
export function binLabel(lower: number, upper: number, integer: boolean, last: boolean, years: boolean): string {
  if (!integer) return `${formatNumber(lower, 2)} a ${formatNumber(upper, 2)}`;
  const top = last ? upper : upper - 1;
  const text = (value: number) => formatNumber(value, 0, !years);
  return top <= lower ? text(lower) : `${text(lower)} a ${text(top)}`;
}

/** FUN-78: what a median, a mean or the histogram left out. */
export function ignoredRowsText(count: number | undefined): string | null {
  if (!count) return null;
  return count === 1 ? "1 fila sin número no cuenta" : `${formatNumber(count)} filas sin número no cuentan`;
}

type Histogram = NonNullable<ExplorePanel["histogram"]>;

/** Whether a histogram's whole-number bins read as years. */
export function histogramYears(histogram: Pick<Histogram, "integer" | "bins">): boolean {
  return histogram.integer && looksLikeYears(histogram.bins[0]?.lower ?? 0, histogram.bins.at(-1)?.upper ?? 0);
}

/**
 * Chip text for an active filter. A range reads like the histogram bin it came
 * from («100 a 149», years as years), so it needs that histogram.
 */
export function filterLabel(
  filter: ExploreFilter,
  histogram?: Pick<Histogram, "column" | "integer" | "bins"> | null,
  dataType = "",
): string {
  if (filter.period) return `${filter.column}: ${periodLabel(filter.period)}`;
  if (filter.range) {
    const { min, max, exclusiveMax } = filter.range;
    const label = histogram?.column === filter.column
      ? binLabel(min, max, histogram.integer, !exclusiveMax, histogramYears(histogram))
      : `${formatNumber(min, 2)} a ${formatNumber(max, 2)}`;
    return `${filter.column}: ${label}`;
  }
  return `${filter.column}: ${(filter.values ?? []).map((value) => valueLabel(value, dataType)).join(", ")}`;
}

export function kpiLabel(kpi: ExploreKpi): string {
  if (kpi.kind === "count") return "Filas";
  if (kpi.kind === "sum") return `Total de ${kpi.column}`;
  return kpi.kind === "median" ? `Mediana de ${kpi.column}` : `Media de ${kpi.column}`;
}

export function kpiValue(kpi: ExploreKpi): string {
  if (kpi.value === null) return "sin valores numéricos";
  if (kpi.year) return formatNumber(kpi.value, 0, false);
  return formatAmount(kpi.value);
}

const MONTH = new Intl.DateTimeFormat("es-ES", { month: "short", timeZone: "UTC" });

/** «2025-07» reads «jul 2025» and «2025-07-09», «9 jul 2025». */
export function periodLabel(period: string): string {
  const [year, month, day] = period.split("-");
  if (!month) return period;
  const name = MONTH.format(new Date(Date.UTC(Number(year), Number(month) - 1, 1)));
  return `${day ? `${Number(day)} ` : ""}${name} ${year}`;
}

/** Cents only matter in small figures. */
export function formatAmount(value: number): string {
  return formatNumber(value, Math.abs(value) >= 1000 ? 0 : 2);
}

/** A figure for an axis or a label over the chart: «5,3 M», «12 mil». */
export function compactAmount(value: number): string {
  const size = Math.abs(value);
  if (size >= 1e6) return `${formatNumber(value / 1e6, size >= 1e8 ? 0 : 1)} M`;
  if (size >= 1e4) return `${formatNumber(value / 1e3, size >= 1e5 ? 0 : 1)} mil`;
  return formatNumber(value, size >= 100 ? 0 : 2);
}

export function metricLabel(metric: ReportMetric): string {
  if (metric.kind === "rows") return "Número de filas";
  return metric.kind === "sum" ? `Suma de ${metric.column}` : `Media de ${metric.column}`;
}

/** Measures a short list shows. */
const SHORT_LIST = 6;

/** The natural figure of the most important columns, and the one in use. */
export function shortMetrics(metrics: ReportMetric[], current: ReportMetric): ReportMetric[] {
  const column = (metric: ReportMetric | undefined) => (metric && metric.kind !== "rows" ? metric.column : undefined);
  const natural = metrics.filter((metric, index) => column(metric) !== column(metrics[index - 1])).slice(0, SHORT_LIST);
  const used = current.kind === "rows" || natural.some((metric) => metricKey(metric) === metricKey(current));
  return used ? natural : [...natural, current];
}

/** A metric as the value of an option, and back. */
export function metricKey(metric: ReportMetric): string {
  return metric.kind === "rows" ? "rows" : `${metric.kind}:${metric.column}`;
}

export function metricFromKey(key: string): ReportMetric {
  const at = key.indexOf(":");
  const kind = key.slice(0, at);
  return kind === "sum" || kind === "average" ? { kind, column: key.slice(at + 1) } : { kind: "rows" };
}

/** What a bar or a point is worth; `null` when its rows have no number. */
export function figureOf(item: { count: number; amount?: number }, metric: ReportMetric): number | null {
  return metric.kind === "rows" ? item.count : item.amount ?? null;
}

/** «28.395.614 (6.268 filas)», or only the rows when they are what is counted. */
export function figureText(item: { count: number; amount?: number }, metric: ReportMetric): string {
  const rows = plural(item.count, "fila", "filas");
  if (metric.kind === "rows") return rows;
  return `${item.amount === undefined ? "sin números" : formatAmount(item.amount)} (${rows})`;
}

/**
 * What every bar of a chart adds up to, for its parts of the whole. `null`
 * when they are not parts: averages, or figures below zero.
 */
export function wholeOf(chart: ExploreCategoryChart, metric: ReportMetric): number | null {
  if (metric.kind === "average") return null;
  const values = chart.bars.map((bar) => figureOf(bar, metric) ?? 0);
  const others = metric.kind === "rows" ? chart.otherCount : chart.otherAmount ?? 0;
  if (others < 0 || values.some((value) => value < 0)) return null;
  const whole = values.reduce((sum, value) => sum + value, others);
  return whole > 0 ? whole : null;
}

export function percentOf(value: number, whole: number): string {
  const percent = (value / whole) * 100;
  return percent > 0 && percent < 1 ? "<1 %" : `${Math.round(percent)} %`;
}

/** The value of a chart with the largest figure, for its card. */
export function leadingBar(chart: ExploreCategoryChart | undefined, metric: ReportMetric): { value: string; share: string | null } | null {
  // Months or hours come in their own order, so the largest may not be first.
  const size = (bar: ExploreCategoryChart["bars"][number]) => figureOf(bar, metric) ?? -Infinity;
  const [first, second] = [...(chart?.bars ?? [])].sort((left, right) => size(right) - size(left));
  const figure = first && figureOf(first, metric);
  if (!chart || !first || !second || first.value === null || figure == null) return null;
  // A tie has no leader.
  if (figureOf(second, metric) === figure) return null;
  const whole = wholeOf(chart, metric);
  return { value: first.value, share: whole === null ? null : percentOf(figure, whole) };
}

/** The most periods a trend shows once its empty ones are filled in. */
const MAX_FILLED_PERIODS = 400;

/** The periods without rows, which the engine leaves out, so time keeps its pace. */
export function filledPeriods(points: ExplorePoint[], metric: ReportMetric): ExplorePoint[] {
  const known = new Map(points.map((point) => [point.period, point]));
  const parts = (points[0]?.period ?? "").split("-").map(Number);
  const last = points.at(-1)?.period;
  if (points.length < 2 || !last || parts.some((part) => !Number.isInteger(part))) return points;
  const filled: ExplorePoint[] = [];
  for (let step = 0; step < MAX_FILLED_PERIODS; step += 1) {
    const [year = 0, month, day] = parts;
    const date = new Date(Date.UTC(
      year + (month === undefined ? step : 0),
      (month ?? 1) - 1 + (month !== undefined && day === undefined ? step : 0),
      (day ?? 1) + (day === undefined ? 0 : step),
    ));
    const period = date.toISOString().slice(0, day !== undefined ? 10 : month !== undefined ? 7 : 4);
    filled.push(known.get(period) ?? { period, count: 0, ...(metric.kind === "sum" ? { amount: 0 } : {}) });
    if (period === last) return filled;
  }
  return points;
}

/** The scale of a trend: from zero, or from below it, up to a round mark over the peak. */
export function trendScale(values: (number | null)[]): { lower: number; upper: number; ticks: number[] } {
  const known = values.filter((value) => value !== null);
  const low = Math.min(0, ...known);
  const high = Math.max(0, ...known);
  const span = high - low || 1;
  const magnitude = 10 ** Math.floor(Math.log10(span));
  // Three to five steps of 1, 2, 2.5 or 5 times a power of ten.
  const step = [0.2, 0.25, 0.5, 1, 2, 2.5].map((factor) => factor * magnitude).find((size) => span / size <= 4) ?? magnitude * 5;
  const from = Math.floor(low / step);
  const to = Math.max(from + 1, Math.ceil(high / step));
  const ticks = Array.from({ length: to - from + 1 }, (_, index) => Number(((from + index) * step).toPrecision(12)));
  return { lower: ticks[0]!, upper: ticks.at(-1)!, ticks };
}
