import { expect, test, type Locator, type Page } from "@playwright/test";

import type { DatasetPreview, ExportResult } from "../src/bridge";
import { axeViolations } from "./support/axe";
import { EVEN_SUMMARY, REPORTS } from "./support/reports";
import { installTauriMock, recordedCalls } from "./support/tauri-mock";

const dataset = {
  fileName: "ventas.csv",
  fileSizeBytes: 128,
  rowCount: 2,
  columnCount: 2,
  columns: [{ name: "ciudad", dataType: "String" }, { name: "total", dataType: "Float64" }],
  rows: [["Cali", "10"], ["Lima", "20"]],
} satisfies DatasetPreview;

const exportResult = {
  fileName: "ventas.parquet",
  fileSizeBytes: 128,
  format: "Parquet",
  protectedColumnCount: 0,
  protectedColumns: [],
  replacedControlCellCount: 0,
} satisfies ExportResult;

const VARIANTS = ["Resumen", "Evolución en el tiempo", "Comparar categorías", "Tabla de detalle"];

async function openDesigner(page: Page, reports = REPORTS) {
  await installTauriMock(page, { dataset, exportResult, reports });
  await page.goto("/");
  await page.getByRole("button", { name: "Elegir archivo" }).click();
  await page.getByRole("button", { name: "Continuar a Entregar" }).click();
  await page.getByRole("radio", { name: "Power BI" }).check();
  await page.getByRole("button", { name: "Diseñar el informe" }).click();
  return page.getByRole("dialog", { name: "Diseñar el informe" });
}

/** What the page cuts: a card, or a key figure that would read as another number. */
function clippedVisuals(dialog: Locator) {
  return dialog.evaluate((root) => {
    const panel = root.querySelector(".sheet-dialog__panel")!;
    const problems = panel.scrollWidth > panel.clientWidth ? ["el diálogo se desplaza en horizontal"] : [];
    const stage = root.querySelector(".report-designer__stage")!;
    // Under 1280 px it scrolls on purpose: its text stops shrinking.
    // This browser hides the scrollbars; the real window shows one of 15 px.
    const sides = getComputedStyle(stage);
    const room = stage.getBoundingClientRect().width - 15 - parseFloat(sides.paddingLeft) - parseFloat(sides.paddingRight) - parseFloat(sides.borderLeftWidth);
    const least = parseFloat(getComputedStyle(root.querySelector(".report-desk")!).minWidth);
    if (window.innerWidth >= 1280 && least > room) problems.push("la página se desplaza en horizontal");
    for (const figure of root.querySelectorAll<HTMLElement>(".report-visual")) {
      if (figure.scrollHeight > figure.clientHeight + 1) problems.push(`«${figure.querySelector("figcaption strong")?.textContent}» se recorta`);
    }
    // A key figure that lost a digit would read as another number.
    for (const figure of root.querySelectorAll<HTMLElement>(".report-card")) {
      const text = document.createRange();
      text.selectNodeContents(figure);
      const card = figure.getBoundingClientRect();
      const { left, right } = text.getBoundingClientRect();
      if (left < card.left - 1 || right > card.right + 1) problems.push(`«${figure.textContent}» no cabe a lo ancho`);
    }
    return problems;
  });
}

test("diseña un informe de Power BI, accesible y sin recortes en cada variante", async ({ page }, testInfo) => {
  const dialog = await openDesigner(page);
  const violations: string[] = [];

  for (const [width, height] of [[1280, 800], [1920, 1032], [900, 640], [320, 720]] as const) {
    await page.setViewportSize({ width, height });
    for (const variant of VARIANTS) {
      const label = `${variant} · ${width} px`;
      await dialog.getByRole("radio", { name: new RegExp(`^${variant}`) }).check();
      await expect(dialog.getByRole("region", { name: "Vista previa" })).toHaveAttribute("aria-busy", "false");
      await expect(dialog.getByRole("figure").first()).toBeVisible();
      violations.push(...await axeViolations(page, label));
      const clipped = await clippedVisuals(dialog);
      expect(clipped, label).toEqual([]);
      // Every choice is in sight on a laptop: a cut list hides that there are more.
      if (width === 1280) {
        const hidden = await dialog.locator(".report-designer__controls").evaluate((controls) => controls.scrollHeight - controls.clientHeight);
        expect(hidden, `${label}: controles fuera de la vista`).toBe(0);
      }
      await testInfo.attach(label, { body: await page.screenshot(), contentType: "image/png" });
    }
  }
  expect(violations, violations.join("\n")).toEqual([]);
});

test("un Resumen de promedios casi iguales cabe entero y es accesible", async ({ page }, testInfo) => {
  const dialog = await openDesigner(page, { ...REPORTS, summary: EVEN_SUMMARY });
  const violations: string[] = [];
  for (const [width, height] of [[1280, 800], [1920, 1032], [320, 720]] as const) {
    await page.setViewportSize({ width, height });
    await expect(dialog.getByRole("table")).toHaveCount(2);
    violations.push(...await axeViolations(page, `${width} px`));
    expect(await clippedVisuals(dialog), `${width} px`).toEqual([]);
    await testInfo.attach(`${width} px`, { body: await page.screenshot(), contentType: "image/png" });
  }
  expect(violations, violations.join("\n")).toEqual([]);
});

test("cambia el informe sobre la propia página y lo crea con su título y su color", async ({ page }, testInfo) => {
  const violations: string[] = [];
  await page.setViewportSize({ width: 1280, height: 800 });
  const dialog = await openDesigner(page);
  await expect(dialog.getByRole("region", { name: "Vista previa" })).toHaveAttribute("aria-busy", "false");
  await expect(dialog.getByText("No salen en la página")).toBeVisible();
  // The page itself is changed by pressing it: its title, its colour and a chart.
  await dialog.locator(".report-visual--header").click();
  await dialog.getByLabel("Título del informe").fill("Ventas 2026");
  violations.push(...await axeViolations(page, "opciones del título"));
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("button", { name: "Cambiar «Ventas 2026»" })).toBeFocused();
  await dialog.locator(".report-visual", { hasText: "Total por método de pago" }).click();
  await expect(dialog.getByRole("form", { name: "Cambiar «Total por método de pago»" })).toBeInViewport({ ratio: 1 });
  violations.push(...await axeViolations(page, "opciones de un gráfico"));
  await dialog.getByRole("button", { name: "Listo" }).click();
  for (const color of ["Azul", "Grafito", "Cálido"]) {
    await dialog.getByRole("radio", { name: color }).check({ force: true });
    violations.push(...await axeViolations(page, `color ${color}`));
  }
  expect(violations, violations.join("\n")).toEqual([]);
  await dialog.getByRole("button", { name: "Usar este diseño" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Ventas 2026 · Suma de total")).toBeVisible();
  await page.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }).check();
  await testInfo.attach("Entregar", { body: await page.screenshot({ fullPage: true }), contentType: "image/png" });
  await page.getByRole("button", { name: "Exportar y crear el informe" }).click();
  await expect(page.getByText("Informe creado")).toBeVisible();
  const calls = await recordedCalls(page);
  const created = calls.filter((call) => call.command === "create_power_bi_report");
  expect(created).toHaveLength(1);
  expect(created[0]!.args).toMatchObject({ design: { title: "Ventas 2026", palette: "warm" } });
  expect(calls.some((call) => call.command === "open_last_export_in_power_bi")).toBe(false);
});
