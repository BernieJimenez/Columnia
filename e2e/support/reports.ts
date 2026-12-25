import type { ReportPreview, ReportVisual } from "../../src/bridge";

const measure = "Suma de total";
const months = Array.from({ length: 24 }, (_, index) => ({
  label: `${2024 + Math.floor(index / 12)}-${String(index % 12 + 1).padStart(2, "0")}`,
  value: 180_000 + Math.round(60_000 * Math.sin(index / 2.2)) + index * 2_500,
}));
const cities = ["Bogotá", "Medellín", "Cali", "Barranquilla", "Santa Cruz de la Sierra", null, "Quito", "Lima"]
  .map((label, index) => ({ label, value: 910_000 - index * 98_000 }));
const channels = [["Tienda", 2_100_300.5], ["Web", 1_800_120], ["Teléfono", 640_000]].map(([label, value]) => ({ label: label as string, value: value as number }));
const quarters = Array.from({ length: 8 }, (_, index) => ({ label: `${2024 + Math.floor(index / 4)} T${index % 4 + 1}`, value: 560_000 + index * 31_000 }));

const visual = (id: number, title: string, box: [number, number, number, number], content: ReportVisual["content"]): ReportVisual => ({
  id: `visual${id}`, title, x: box[0], y: box[1], width: box[2], height: box[3], content,
});

function preview(template: ReportPreview["design"]["template"], visuals: ReportVisual[]): ReportPreview {
  return {
    design: { template, metric: { kind: "sum", column: "total" }, date: "fecha", categories: ["ciudad", "canal"], tableColumns: ["fecha", "ciudad", "canal", "total"] },
    width: 1280,
    height: 720,
    visuals,
    unavailable: null,
    options: { measures: ["total"], dates: ["fecha"], categories: ["ciudad", "canal"], textDates: ["alta"], textNumbers: [] },
  };
}

/** The four pages of «Diseñar el informe» with the boxes the engine gives them. */
export const REPORTS: Record<string, ReportPreview> = {
  summary: preview("summary", [
    visual(1, "Filas", [24, 24, 400, 128], { kind: "card", value: 24_300 }),
    visual(2, measure, [440, 24, 400, 128], { kind: "card", value: 4_961_009.4 }),
    visual(3, "Promedio de total", [856, 24, 400, 128], { kind: "card", value: 447.91 }),
    visual(4, `${measure} por ciudad`, [24, 168, 608, 528], { kind: "bars", items: cities, moreCount: 3 }),
    visual(5, `${measure} por mes`, [648, 168, 608, 528], { kind: "line", items: months }),
  ]),
  evolution: preview("evolution", [
    visual(1, `${measure} por mes`, [24, 24, 1232, 376], { kind: "line", items: months }),
    visual(2, `${measure} por trimestre`, [24, 416, 608, 280], { kind: "columns", items: quarters, moreCount: 0 }),
    visual(3, `${measure} por ciudad`, [648, 416, 608, 280], { kind: "bars", items: cities, moreCount: 3 }),
  ]),
  categories: preview("categories", [
    visual(1, "ciudad", [24, 24, 264, 328], { kind: "slicer", values: cities.slice(0, 6).map((city) => city.label), moreCount: 5 }),
    visual(2, `${measure} por ciudad`, [304, 24, 952, 328], { kind: "bars", items: cities, moreCount: 3 }),
    visual(3, "canal", [24, 368, 264, 328], { kind: "slicer", values: channels.map((channel) => channel.label), moreCount: 0 }),
    visual(4, `${measure} por canal`, [304, 368, 952, 328], { kind: "bars", items: channels, moreCount: 0 }),
  ]),
  detail: preview("detail", [
    visual(1, "ciudad", [24, 24, 608, 88], { kind: "slicer", values: ["Cali"], moreCount: 0 }),
    visual(2, "canal", [648, 24, 608, 88], { kind: "slicer", values: ["Web"], moreCount: 0 }),
    visual(3, "Detalle", [24, 128, 1232, 568], {
      kind: "table",
      columns: ["fecha", "ciudad", "canal", "total"],
      rows: Array.from({ length: 14 }, (_, index) => [`2024-01-${String(index + 1).padStart(2, "0")}`, cities[index % 8]!.label, channels[index % 3]!.label, String(120.5 + index * 7)]),
    }),
  ]),
};
