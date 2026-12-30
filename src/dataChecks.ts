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
    case "rareNegatives":
      return `${check.count === 1 ? "1 valor negativo (" : `${check.count.toLocaleString("es-ES")} valores negativos (hasta `}${figure(check.value)}) en una columna casi siempre positiva. ${check.count === 1 ? "Compruébalo" : "Compruébalos"}.`;
    case "misplaced":
      return `${plural(check.count, "valor", "valores")} de «${check.column}» ${check.count === 1 ? "parece" : "parecen"} de «${check.key}» (${(check.names ?? []).map((name) => `«${name}»`).join(", ")}). ${check.count === 1 ? "Corrígelo" : "Corrígelos"} en Limpiar.`;
    case "repeated":
      return `el mismo importe se repite en cada fila de «${check.key}» y se suma varias veces. Contado una vez por «${check.key}», ${without}.`;
    case "few": {
      const names = check.names ?? [];
      if (names.length > 1) {
        const fewest = check.fewest ?? check.count;
        const rows = fewest === check.count ? plural(check.count, "fila", "filas") : `${fewest} a ${check.count} filas`;
        return `${names.length} de las medias más altas (${names.slice(0, 3).join(", ")}${names.length > 3 ? "…" : ""}) salen de ${rows}. No las compares con las demás.`;
      }
      return `la media de «${check.key}» (${figure(check.figure)}) sale de solo ${plural(check.count, "fila", "filas")}. No la compares con las demás.`;
    }
    case "duplicates":
      return `${plural(check.count, "fila repetida cuenta", "filas repetidas cuentan")} más de una vez. Se quitan en Limpiar.`;
  }
}
