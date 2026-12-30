import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(process.cwd(), "src", "features", "explore", "explore.css"), "utf8");

describe("estilos de Explorar", () => {
  it("cada cifra es una tarjeta con su borde, sin celdas grises entre ellas (AUD-071)", () => {
    const row = /\.explore__kpis\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(row).not.toMatch(/background/);
    expect(css).toMatch(/\.explore__kpi\s*\{[^}]*border:\s*1px solid var\(--border-subtle\)/);
    expect(css).toMatch(/@media \(forced-colors: active\)\s*\{[^@]*\.explore__kpi,[^{]*\{[^}]*border:\s*1px solid CanvasText/);
  });

  it("la etiqueta de una barra admite dos líneas en lugar de cortarse con puntos suspensivos (AUD-070)", () => {
    const label = /\.explore__label\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(label).toMatch(/-webkit-line-clamp:\s*2/);
    expect(label).not.toMatch(/text-overflow|white-space:\s*nowrap/);
  });

  it("marca la selección de histograma y tendencia con un contorno sobre el relleno, también en colores forzados", () => {
    expect(css).toMatch(/\.explore__column\[aria-pressed="true"\] \.explore__fill\s*\{[^}]*outline:\s*2px solid var\(--text-primary\)/);
    expect(css).toMatch(/@media \(forced-colors: active\)[\s\S]*\.explore__column\[aria-pressed="true"\] \.explore__fill\s*\{[^}]*outline:\s*2px solid CanvasText/);
  });

  it("las columnas miden al menos 24 px (WCAG 2.5.8) y el eje se desplaza con ellas", () => {
    expect(css).toMatch(/\.explore__columns\s*\{[^}]*minmax\(24px, 1fr\)/);
    expect(/\.explore__columns\s*\{([^}]*)\}/.exec(css)?.[1]).not.toMatch(/overflow/);
    expect(css).toMatch(/\.explore__scroll\s*\{[^}]*overflow-x:\s*auto/);
    // Without it, overflow-y computes to auto and the axis text adds a vertical scrollbar.
    expect(css).toMatch(/\.explore__scroll\s*\{[^}]*overflow-y:\s*hidden/);
  });

  it("los avisos informativos son neutros, no ámbar, y las tablas tienen tope de alto", () => {
    const info = /\.explore__info\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(info).not.toMatch(/#c98a2f|#fff7e8/i);
    expect(css).toMatch(/\.explore__table-scroll\s*\{[^}]*max-height/);
  });

  it("las tarjetas no se estiran a la altura de la vecina y «Ver como tabla» es una acción de texto de 44 px", () => {
    expect(/\.explore__grid\s*\{([^}]*)\}/.exec(css)?.[1]).toMatch(/align-items:\s*start/);
    const summary = /\.explore__table summary\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(summary).toMatch(/min-height:\s*44px/);
    expect(summary).toMatch(/color:\s*var\(--accent\)/);
  });

  it("los selectores de «Personalizar» llevan el estilo de los de la app: borde de control y 44 px de alto", () => {
    const select = /\.explore__custom select\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(select).toMatch(/min-height:\s*44px/);
    expect(select).toMatch(/border:\s*1px solid var\(--control-border\)/);
    expect(select).toMatch(/background:\s*var\(--surface-raised\)/);
  });

  it("el texto del encabezado de filtros crece y se encoge, para que «Personalizar» no cambie de fila", () => {
    const message = /\.explore__message\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(message).toMatch(/flex:\s*1 1/);
    expect(message).toMatch(/min-width:\s*0/);
  });

  it("con «Ver todas» el selector de medidas baja a su propia fila y no tapa el texto de la cabecera", () => {
    expect(css).toMatch(/\.explore__filters:not\(:has\(\.explore__all,[^{]*\{ margin-top: -62px/);
  });
});
