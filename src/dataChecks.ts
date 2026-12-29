import type { DataCheck } from "./bridge";
import { plural } from "./plural";

/** Cents only matter in small figures. */
function figure(value: number | null): string {
  if (value === null) return "—";
  return value.toLocaleString("es-ES", { maximumFractionDigits: Math.abs(value) >= 1000 ? 0 : 2, useGrouping: true });
}

/**
 * One check in words: what the data hold, and the figure without it. Never
 * says it is wrong: a return or a very expensive car can be right.
 */
export function dataCheckText(check: DataCheck): string {
  const what = check.average ? "la media" : "la suma";
  const without = `${what} sería ${figure(check.without)} en vez de ${figure(check.figure)}`;
  switch (check.kind) {
    case "extremes":
      return `${check.count === 1 ? "un valor" : plural(check.count, "valor", "valores")} muy por encima de lo normal: ${check.count === 1 ? "" : "llegan a "}${figure(check.value)}, y casi todos los demás no pasan de ${figure(check.usual)}. Sin ${check.count === 1 ? "él" : "ellos"}, ${without}.`;
    case "codes":
      return `${figure(check.value)} aparece en ${plural(check.count, "fila", "filas")} y parece un código de «sin dato». Sin él, ${without}.`;
    case "zeros":
      return `el ${Math.round((check.value ?? 0) * 100)} % de las filas vale 0. Si ahí 0 significa «sin dato», ${without}.`;
    case "negatives":
      return `${plural(check.count, "fila negativa resta", "filas negativas restan")} ${figure(Math.abs(check.value ?? 0))} (suelen ser devoluciones). Sin ${check.count === 1 ? "ella" : "ellas"}, ${without}.`;
    case "repeated":
      return `el mismo importe se repite en cada fila de «${check.key}» y se suma varias veces. Contado una vez por «${check.key}», ${without}.`;
    case "few":
      return `la media de «${check.key}» (${figure(check.figure)}) sale de solo ${plural(check.count, "fila", "filas")}. No la compares con las demás.`;
    case "duplicates":
      return `${plural(check.count, "fila repetida cuenta", "filas repetidas cuentan")} más de una vez. Se quitan en Limpiar.`;
  }
}
