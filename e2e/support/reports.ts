import type { ReportEdit, ReportPreview, ReportVisual } from "../../src/bridge";

const months = Array.from({ length: 24 }, (_, index) => ({
  label: `${2024 + Math.floor(index / 12)}-${String(index % 12 + 1).padStart(2, "0")}`,
  value: 180_000 + Math.round(60_000 * Math.sin(index / 2.2)) + index * 2_500,
}));
const cities = ["Bogotá", "Medellín", "Cali", "Barranquilla", "Santa Cruz de la Sierra", "Cartagena", "Quito", "Lima"]
  .map((label, index) => ({ label, value: 910_000 - index * 98_000 }));
const channels = [["Tienda", 2_100_300.5], ["Web", 1_800_120], ["Teléfono", 640_000]].map(([label, value]) => ({ label: label as string, value: value as number }));
const quarters = Array.from({ length: 8 }, (_, index) => ({ label: `${2024 + Math.floor(index / 4)} T${index % 4 + 1}`, value: 560_000 + index * 31_000 }));

const categories = [["Electrodomésticos y tecnología", 1_720_400], ["Hogar", 1_130_000], ["Ropa", 820_300], ["Deporte", 560_000], ["Juguetes", 380_700], ["Libros", 210_000], ["Belleza", 139_609]].map(([label, value]) => ({ label: label as string, value: value as number }));
const payments = [["Tarjeta", 2_400_000], ["Efectivo", 1_300_000], ["Transferencia bancaria", 900_000], ["Contra entrega", 361_009]].map(([label, value]) => ({ label: label as string, value: value as number }));

const exact = { unit: 1, decimals: 0 };
const thousands = { unit: 1_000, decimals: 0 };

const visual = (id: number, title: string, subtitle: string | null, box: [number, number, number, number], content: ReportVisual["content"], column: string | null = null): ReportVisual => ({
  id: `visual${id}`, title, subtitle, x: box[0], y: box[1], width: box[2], height: box[3], notes: [], column, edits: editsOf(title, content), content,
});

/** What the engine lets change on each visual: only «total» is the main measure. */
function editsOf(title: string, { kind }: ReportVisual["content"]): ReportEdit[] {
  if (kind === "header") return ["title"];
  if (kind === "slicer") return ["category"];
  if (kind === "card") return title === "Total" || title === "Total promedio" ? ["metric"] : [];
  if (kind === "table") return [];
  return [kind === "line" || kind === "columns" ? "date" : "category", "metric"];
}

const PALETTES: ReportPreview["options"]["palettes"] = [
  { id: "green", high: "#0b6b5d", low: "#7fc0b3", main: "#008672", desk: "#eef3f1", edge: "#dbe5e1", series: ["#008672", "#d97b16", "#3b74c9", "#c0508f", "#6f9a1f", "#6a4fb5"] },
  { id: "blue", high: "#1f4e8c", low: "#9dbce4", main: "#3b74c9", desk: "#eef2f8", edge: "#d9e2ee", series: ["#3b74c9", "#d97b16", "#c0508f", "#6f9a1f", "#6a4fb5", "#008672"] },
  { id: "graphite", high: "#37474f", low: "#aab7bd", main: "#546e7a", desk: "#f0f2f3", edge: "#dde2e4", series: ["#3b74c9", "#d97b16", "#c0508f", "#6f9a1f", "#6a4fb5", "#008672"] },
  { id: "warm", high: "#9a3f1d", low: "#eeb08f", main: "#c2571f", desk: "#f8f2ec", edge: "#eaded2", series: ["#c2571f", "#3b74c9", "#008672", "#6a4fb5", "#6f9a1f", "#c0508f"] },
];

function preview(template: ReportPreview["design"]["template"], visuals: ReportVisual[]): ReportPreview {
  return {
    design: { template, metric: { kind: "sum", column: "total" }, date: "fecha", categories: ["ciudad", "canal"], otherMetrics: [], tableColumns: ["fecha", "ciudad", "canal", "total"], title: null, palette: "green" },
    width: 1280,
    height: 720,
    visuals,
    unavailable: null,
    // Long enough to make the desk scroll: the page must keep its width.
    checks: [
      { kind: "extremes", column: "total", count: 2, average: false, value: 2_360_457, usual: 239_451, figure: 4_961_009, without: 2_600_552, key: null },
      { kind: "negatives", column: "total", count: 120, average: false, value: -48_000, usual: null, figure: 4_961_009, without: 5_009_009, key: null },
      { kind: "duplicates", column: null, count: 12, average: false, value: null, usual: null, figure: null, without: null, key: null },
    ],
    leftOut: [],
    locale: "es-DO",
    options: { measures: ["total"], metrics: [{ kind: "sum", column: "total" }, { kind: "average", column: "total" }], dates: ["fecha"], categories: ["ciudad", "canal"], textDates: ["alta"], textNumbers: [], palettes: PALETTES },
  };
}

const header = (title: string, subtitle: string) => visual(1, title, subtitle, [0, 0, 1280, 64], { kind: "header" });
const sorted = "Suma, de mayor a menor";
const byCity = { kind: "bars", items: cities, moreCount: 3, lowest: 41_000, even: false, format: exact } as const;
// A low card shows fewer bars, as the engine decides.
const fewCities = { ...byCity, items: cities.slice(0, 5), moreCount: 6 };

/** A title of the summary says it all: only the header has a second line. */
const single = (id: number, title: string, box: [number, number, number, number], content: ReportVisual["content"], column?: string) => visual(id, title, null, box, content, column);
const decimals = { unit: 1, decimals: 2 };

// The summary holds every measure and category, so it needs more columns than the rest.
const base = preview("summary", [
  header("Resumen", "Total, cantidad y precio unitario por mes, ciudad, canal, categoría y método de pago"),
  single(2, "Filas", [24, 80, 233, 108], { kind: "card", value: 24_300, format: exact, change: "nov 2025: -3 % vs oct", main: false }),
  single(3, "Total", [273, 80, 233, 108], { kind: "card", value: 1_234_567_890, format: exact, change: "nov 2025: +12 % vs oct", main: true }),
  single(4, "Total promedio", [522, 80, 233, 108], { kind: "card", value: 447.91, format: decimals, change: "nov 2025: +15 % vs oct", main: false }),
  single(5, "Total de cantidad", [771, 80, 233, 108], { kind: "card", value: 71_480, format: exact, change: "nov 2025: 0 % vs oct", main: false }),
  single(6, "Precio unitario promedio", [1020, 80, 236, 108], { kind: "card", value: 82.75, format: decimals, change: "sept 2025: +999 % vs ago", main: false }),
  single(7, "Total por mes", [24, 204, 816, 238], { kind: "line", items: months, even: false, format: thousands }),
  single(8, "Total por ciudad", [856, 204, 400, 238], fewCities, "ciudad"),
  single(9, "Total por canal", [24, 458, 400, 238], { kind: "share", items: channels }, "canal"),
  single(10, "Total por categoría", [440, 458, 400, 238], { kind: "bars", items: categories.slice(0, 5), moreCount: 2, lowest: 139_609, even: false, format: exact }, "categoria"),
  single(11, "Total por método de pago", [856, 458, 400, 238], { kind: "bars", items: payments, moreCount: 0, lowest: 361_009, even: false, format: exact }, "metodo_de_pago"),
]);
const summary: ReportPreview = {
  ...base,
  design: { ...base.design, categories: ["ciudad", "canal", "categoria", "metodo_de_pago"], otherMetrics: [{ kind: "sum", column: "cantidad" }, { kind: "average", column: "precio_unitario" }] },
  leftOut: ["id_pedido", "correo_del_cliente", "alta"],
  options: { ...base.options, measures: ["total", "cantidad", "precio_unitario"], metrics: [{ kind: "sum", column: "total" }, { kind: "sum", column: "cantidad" }, { kind: "average", column: "precio_unitario" }], categories: ["ciudad", "canal", "categoria", "metodo_de_pago"] },
};

const averages = [["alta", 0.34], ["media", 0.33], ["baja", 0.33]] as const;
const table = (values: ReadonlyArray<readonly [string, number]>, heading: string) => ({
  kind: "breakdown" as const,
  columns: [heading, "% de filas", "Uso de CPU", "Uso de memoria", "Tráfico de red", "Consumo eléctrico"],
  rows: values.map(([label, share], index) => ({ label, share, values: [49.92 + index / 40, 50.02 - index / 50, 499.46 + index / 3, 250.21] })),
  moreCount: 0,
  formats: [decimals, decimals, decimals, decimals],
});
const missing = { kind: "text", text: "Sin este dato: 10 % de las filas" } as const;
const range = (to: number) => [{ kind: "range" as const, before: "De", from: 0, to, decimals: 0 }];
const months6 = [308_533, 277_996, 307_450, 297_624, 309_916, 12_896].map((value, index) => ({ label: `2023-0${index + 1}`, value }));

/** The summary of a file whose averages hardly change. */
export const EVEN_SUMMARY: ReportPreview = {
  ...summary,
  visuals: [
    header("Resumen", "Uso de CPU promedio por mes, tipo de tarea, prioridad de tarea y estado de tarea"),
    single(2, "Filas", [24, 80, 233, 108], { kind: "card", value: 2_000_000, format: exact, change: "may 2023: +4 % vs abr", main: false }),
    { ...single(3, "Uso de CPU promedio", [273, 80, 233, 108], { kind: "card", value: 49.96, format: decimals, change: null, main: true }), notes: range(100) },
    { ...single(4, "Uso de memoria promedio", [522, 80, 233, 108], { kind: "card", value: 49.99, format: decimals, change: null, main: false }), notes: range(100) },
    { ...single(5, "Tráfico de red promedio", [771, 80, 233, 108], { kind: "card", value: 499.88, format: decimals, change: null, main: false }), notes: range(1_000) },
    { ...single(6, "Consumo eléctrico promedio", [1020, 80, 236, 108], { kind: "card", value: 250.21, format: decimals, change: null, main: false }), notes: range(500) },
    { ...single(7, "Filas por mes", [24, 204, 816, 238], { kind: "columns", items: months6, format: thousands }), notes: [{ kind: "text", text: "jun 2023 solo llega al día 2" }, { kind: "text", text: "Sin fecha: 10 % de las filas" }] },
    { ...single(8, "Filas por tipo de tarea", [856, 204, 400, 238], { kind: "share", items: channels }, "tipo"), notes: [missing] },
    { ...single(9, "Por prioridad de tarea", [24, 458, 400, 238], table(averages, "Prioridad de tarea"), "prioridad"), notes: [missing] },
    { ...single(10, "Por estado de tarea", [440, 458, 400, 238], table([["completada con incidencias", 0.4], ["en espera", 0.3], ["en curso", 0.15], ["parada", 0.1], ["otra", 0.05]], "Estado de tarea"), "estado"), notes: [missing] },
    { ...single(11, "Uso de CPU promedio por mes", [856, 458, 400, 238], { kind: "line", items: months6.map(({ label }, index) => ({ label, value: 49.94 + index / 80 })), even: true, format: decimals }), notes: [{ kind: "range", before: "Casi igual todos los meses: de", from: 49.94, to: 50.01, decimals: 2 }] },
  ],
};

/** The four pages of «Diseñar el informe» with the boxes the engine gives them. */
export const REPORTS: Record<string, ReportPreview> = {
  summary,
  evolution: preview("evolution", [
    header("Evolución", "Total por mes y ciudad"),
    visual(2, "Total por mes", "Suma de cada mes", [24, 80, 1232, 336], { kind: "line", items: months, even: false, format: thousands }),
    visual(3, "Total por trimestre", "Suma de cada trimestre", [24, 432, 608, 264], { kind: "columns", items: quarters, format: thousands }),
    visual(4, "Total por ciudad", sorted, [648, 432, 608, 264], fewCities, "ciudad"),
  ]),
  categories: preview("categories", [
    header("Comparación", "Total por ciudad y canal"),
    visual(2, "Ciudad", null, [24, 80, 264, 300], { kind: "slicer", values: cities.slice(0, 6).map((city) => city.label), moreCount: 5 }, "ciudad"),
    visual(3, "Total por ciudad", sorted, [304, 80, 952, 300], byCity, "ciudad"),
    visual(4, "Canal", null, [24, 396, 264, 300], { kind: "slicer", values: channels.map((channel) => channel.label), moreCount: 0 }, "canal"),
    visual(5, "Total por canal", sorted, [304, 396, 952, 300], { kind: "bars", items: channels, moreCount: 0, lowest: 640_000, even: false, format: exact }, "canal"),
  ]),
  detail: preview("detail", [
    header("Detalle", "Todas las filas, con sus filtros"),
    visual(2, "Ciudad", null, [24, 80, 608, 92], { kind: "slicer", values: ["Cali"], moreCount: 0 }, "ciudad"),
    visual(3, "Canal", null, [648, 80, 608, 92], { kind: "slicer", values: ["Web"], moreCount: 0 }, "canal"),
    visual(4, "Filas", "En el orden del archivo", [24, 188, 1232, 508], {
      kind: "table",
      columns: ["fecha", "ciudad", "canal", "total"],
      numeric: [false, false, false, true],
      rows: Array.from({ length: 14 }, (_, index) => [`2024-01-${String(index + 1).padStart(2, "0")}`, cities[index % 8]!.label, channels[index % 3]!.label, String(120.5 + index * 7)]),
    }),
  ]),
};
