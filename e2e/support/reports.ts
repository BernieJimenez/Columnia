import type { ReportPreview, ReportVisual } from "../../src/bridge";

const months = Array.from({ length: 24 }, (_, index) => ({
  label: `${2024 + Math.floor(index / 12)}-${String(index % 12 + 1).padStart(2, "0")}`,
  value: 180_000 + Math.round(60_000 * Math.sin(index / 2.2)) + index * 2_500,
}));
const cities = ["Bogotá", "Medellín", "Cali", "Barranquilla", "Santa Cruz de la Sierra", null, "Quito", "Lima"]
  .map((label, index) => ({ label, value: 910_000 - index * 98_000 }));
const channels = [["Tienda", 2_100_300.5], ["Web", 1_800_120], ["Teléfono", 640_000]].map(([label, value]) => ({ label: label as string, value: value as number }));
const quarters = Array.from({ length: 8 }, (_, index) => ({ label: `${2024 + Math.floor(index / 4)} T${index % 4 + 1}`, value: 560_000 + index * 31_000 }));

const categories = [["Electrodomésticos y tecnología", 1_720_400], ["Hogar", 1_130_000], ["Ropa", 820_300], ["Deporte", 560_000], ["Juguetes", 380_700], ["Libros", 210_000], ["Belleza", 139_609]].map(([label, value]) => ({ label: label as string, value: value as number }));
const payments = [["Tarjeta", 2_400_000], ["Efectivo", 1_300_000], ["Transferencia bancaria", 900_000], ["Contra entrega", 361_009]].map(([label, value]) => ({ label: label as string, value: value as number }));

const exact = { unit: 1, decimals: 0 };
const thousands = { unit: 1_000, decimals: 0 };

const visual = (id: number, title: string, subtitle: string | null, box: [number, number, number, number], content: ReportVisual["content"]): ReportVisual => ({
  id: `visual${id}`, title, subtitle, x: box[0], y: box[1], width: box[2], height: box[3], content,
});

function preview(template: ReportPreview["design"]["template"], visuals: ReportVisual[]): ReportPreview {
  return {
    design: { template, metric: { kind: "sum", column: "total" }, date: "fecha", categories: ["ciudad", "canal"], otherMetrics: [], tableColumns: ["fecha", "ciudad", "canal", "total"] },
    width: 1280,
    height: 720,
    visuals,
    unavailable: null,
    leftOut: [],
    options: { measures: ["total"], dates: ["fecha"], categories: ["ciudad", "canal"], textDates: ["alta"], textNumbers: [] },
  };
}

const header = (title: string, subtitle: string) => visual(1, title, subtitle, [0, 0, 1280, 64], { kind: "header" });
const sorted = "Suma, de mayor a menor";
const byCity = { kind: "bars", items: cities, moreCount: 3, lowest: 41_000, format: exact } as const;
// A low card shows fewer bars, as the engine decides.
const fewCities = { ...byCity, items: cities.slice(0, 5), moreCount: 6 };

/** A title of the summary says it all: only the header has a second line. */
const single = (id: number, title: string, box: [number, number, number, number], content: ReportVisual["content"]) => visual(id, title, null, box, content);
const decimals = { unit: 1, decimals: 2 };

// The summary holds every measure and category, so it needs more columns than the rest.
const base = preview("summary", [
  header("Resumen", "Total, cantidad y precio unitario por mes, ciudad, canal, categoría y método de pago"),
  single(2, "Filas", [24, 80, 233, 96], { kind: "card", value: 24_300, format: exact }),
  single(3, "Total", [273, 80, 233, 96], { kind: "card", value: 1_234_567_890, format: exact }),
  single(4, "Total promedio", [522, 80, 233, 96], { kind: "card", value: 447.91, format: decimals }),
  single(5, "Total de cantidad", [771, 80, 233, 96], { kind: "card", value: 71_480, format: exact }),
  single(6, "Precio unitario promedio", [1020, 80, 236, 96], { kind: "card", value: 82.75, format: decimals }),
  single(7, "Total por mes", [24, 192, 816, 244], { kind: "line", items: months, format: thousands }),
  single(8, "Total por ciudad", [856, 192, 400, 244], fewCities),
  single(9, "Total por canal", [24, 452, 400, 244], { kind: "share", items: channels }),
  single(10, "Total por categoría", [440, 452, 400, 244], { kind: "bars", items: categories.slice(0, 5), moreCount: 2, lowest: 139_609, format: exact }),
  single(11, "Total por método de pago", [856, 452, 400, 244], { kind: "bars", items: payments, moreCount: 0, lowest: 361_009, format: exact }),
]);
const summary: ReportPreview = {
  ...base,
  design: { ...base.design, categories: ["ciudad", "canal", "categoria", "metodo_de_pago"], otherMetrics: [{ kind: "sum", column: "cantidad" }, { kind: "average", column: "precio_unitario" }] },
  leftOut: ["id_pedido", "correo_del_cliente", "alta"],
  options: { ...base.options, measures: ["total", "cantidad", "precio_unitario"], categories: ["ciudad", "canal", "categoria", "metodo_de_pago"] },
};

/** The four pages of «Diseñar el informe» with the boxes the engine gives them. */
export const REPORTS: Record<string, ReportPreview> = {
  summary,
  evolution: preview("evolution", [
    header("Evolución", "Total por mes y ciudad"),
    visual(2, "Total por mes", "Suma de cada mes", [24, 80, 1232, 336], { kind: "line", items: months, format: thousands }),
    visual(3, "Total por trimestre", "Suma de cada trimestre", [24, 432, 608, 264], { kind: "columns", items: quarters, format: thousands }),
    visual(4, "Total por ciudad", sorted, [648, 432, 608, 264], fewCities),
  ]),
  categories: preview("categories", [
    header("Comparación", "Total por ciudad y canal"),
    visual(2, "Ciudad", null, [24, 80, 264, 300], { kind: "slicer", values: cities.slice(0, 6).map((city) => city.label), moreCount: 5 }),
    visual(3, "Total por ciudad", sorted, [304, 80, 952, 300], byCity),
    visual(4, "Canal", null, [24, 396, 264, 300], { kind: "slicer", values: channels.map((channel) => channel.label), moreCount: 0 }),
    visual(5, "Total por canal", sorted, [304, 396, 952, 300], { kind: "bars", items: channels, moreCount: 0, lowest: 640_000, format: exact }),
  ]),
  detail: preview("detail", [
    header("Detalle", "Todas las filas, con sus filtros"),
    visual(2, "Ciudad", null, [24, 80, 608, 92], { kind: "slicer", values: ["Cali"], moreCount: 0 }),
    visual(3, "Canal", null, [648, 80, 608, 92], { kind: "slicer", values: ["Web"], moreCount: 0 }),
    visual(4, "Filas", "En el orden del archivo", [24, 188, 1232, 508], {
      kind: "table",
      columns: ["fecha", "ciudad", "canal", "total"],
      numeric: [false, false, false, true],
      rows: Array.from({ length: 14 }, (_, index) => [`2024-01-${String(index + 1).padStart(2, "0")}`, cities[index % 8]!.label, channels[index % 3]!.label, String(120.5 + index * 7)]),
    }),
  ]),
};
