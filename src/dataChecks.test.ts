import { describe, expect, it } from "vitest";

import type { DataCheck } from "./bridge";
import { dataCheckText } from "./dataChecks";

const check = (patch: Partial<DataCheck>): DataCheck => ({
  kind: "extremes", column: "km", count: 1, average: true, value: null, usual: null, figure: null, without: null, key: null, ...patch,
});

describe("dataCheckText", () => {
  it("dice qué hay en los datos y la cifra sin ello", () => {
    expect(dataCheckText(check({ value: 2360457, usual: 242000, figure: 73995.7, without: 73400.2 }))).toBe(
      "un valor muy por encima de lo normal: 2.360.457, y casi todos los demás no pasan de 242.000. Sin él, la media sería 73.400 en vez de 73.996.",
    );
    expect(dataCheckText(check({ count: 2, value: 9, usual: 1, figure: 2, without: 1 }))).toContain("2 valores muy por encima de lo normal: llegan a 9,");
    expect(dataCheckText(check({ kind: "zeros", count: 600, value: 0.584, figure: 44.87, without: 107.3 }))).toBe(
      "el 58 % de las filas vale 0. Si ahí 0 significa «sin dato», la media sería 107,3 en vez de 44,87.",
    );
    expect(dataCheckText(check({ kind: "negatives", average: false, count: 10587, value: -480000, figure: 5162502, without: 5642502 }))).toBe(
      "10.587 filas negativas restan 480.000 (suelen ser devoluciones). Sin ellas, la suma sería 5.642.502 en vez de 5.162.502.",
    );
    expect(dataCheckText(check({ kind: "repeated", average: false, key: "pedido_id", figure: 400, without: 100 }))).toBe(
      "el mismo importe se repite en cada fila de «pedido_id» y se suma varias veces. Contado una vez por «pedido_id», la suma sería 100 en vez de 400.",
    );
    expect(dataCheckText(check({ kind: "codes", count: 12, value: 99999, figure: 1060, without: 74.5 }))).toMatch(/^99\.999 aparece en 12 filas/);
    expect(dataCheckText(check({ kind: "few", column: "owner", key: "Test Drive Car", count: 5, figure: 4403800 }))).toBe(
      "la media de «Test Drive Car» (4.403.800) sale de solo 5 filas. No la compares con las demás.",
    );
    expect(dataCheckText(check({ kind: "few", column: "State", count: 3, fewest: 1, names: ["WI", "IN", "UT", "MN", "BC"] }))).toBe(
      "5 de las medias más altas (WI, IN, UT…) salen de 1 a 3 filas. No las compares con las demás.",
    );
    expect(dataCheckText(check({ kind: "few", count: 2, fewest: 2, names: ["a", "b"] }))).toBe(
      "2 de las medias más altas (a, b) salen de 2 filas. No las compares con las demás.",
    );
    expect(dataCheckText(check({ kind: "rareNegatives", column: "Demand Forecast", count: 144, value: -9.79 }))).toBe(
      "144 valores negativos (hasta -9,79) en una columna casi siempre positiva. Compruébalos.",
    );
    expect(dataCheckText(check({ kind: "rareNegatives", count: 1, value: -2 }))).toBe("1 valor negativo (-2) en una columna casi siempre positiva. Compruébalo.");
    expect(dataCheckText(check({ kind: "misplaced", column: "rating", key: "duration", count: 3, names: ["74 min", "84 min", "66 min"] }))).toBe(
      "3 valores de «rating» parecen de «duration» («74 min», «84 min», «66 min»). Corrígelos en Limpiar.",
    );
    expect(dataCheckText(check({ kind: "duplicates", column: null, count: 1 }))).toBe("1 fila repetida cuenta más de una vez. Se quitan en Limpiar.");
  });
});
