import { expect, test } from "@playwright/test";

import type { DatasetPreview, ExportResult } from "../src/bridge";
import { axeViolations } from "./support/axe";
import { REPORTS } from "./support/reports";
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

test("diseña un informe de Power BI, accesible y sin recortes en cada variante", async ({ page }, testInfo) => {
  await installTauriMock(page, { dataset, exportResult, reports: REPORTS });
  await page.goto("/");
  await page.getByRole("button", { name: "Elegir archivo" }).click();
  await page.getByRole("button", { name: "Continuar a Entregar" }).click();
  await page.getByRole("radio", { name: "Power BI" }).check();
  await page.getByRole("button", { name: "Diseñar el informe" }).click();
  const dialog = page.getByRole("dialog", { name: "Diseñar el informe" });
  const violations: string[] = [];

  for (const [width, height] of [[1280, 800], [1920, 1032], [900, 640], [320, 720]] as const) {
    await page.setViewportSize({ width, height });
    for (const variant of VARIANTS) {
      const label = `${variant} · ${width} px`;
      await dialog.getByRole("radio", { name: new RegExp(`^${variant}`) }).check();
      await expect(dialog.getByRole("region", { name: "Vista previa" })).toHaveAttribute("aria-busy", "false");
      await expect(dialog.getByRole("figure").first()).toBeVisible();
      violations.push(...await axeViolations(page, label));
      const clipped = await dialog.evaluate((root) => {
        const panel = root.querySelector(".sheet-dialog__panel")!;
        const problems = panel.scrollWidth > panel.clientWidth ? ["el diálogo se desplaza en horizontal"] : [];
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
      expect(clipped, label).toEqual([]);
      await testInfo.attach(label, { body: await page.screenshot(), contentType: "image/png" });
    }
  }
  expect(violations, violations.join("\n")).toEqual([]);

  await page.setViewportSize({ width: 1280, height: 800 });
  await dialog.getByRole("radio", { name: /^Resumen/ }).check();
  await expect(dialog.getByRole("region", { name: "Vista previa" })).toHaveAttribute("aria-busy", "false");
  await expect(dialog.getByText("No salen en la página")).toBeVisible();
  await dialog.getByRole("button", { name: "Usar este diseño" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Resumen · Suma de total")).toBeVisible();
  await page.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }).check();
  await testInfo.attach("Entregar", { body: await page.screenshot({ fullPage: true }), contentType: "image/png" });
  await page.getByRole("button", { name: "Exportar y crear el informe" }).click();
  await expect(page.getByText("Informe creado")).toBeVisible();
  const calls = await recordedCalls(page);
  expect(calls.filter((call) => call.command === "create_power_bi_report")).toHaveLength(1);
  expect(calls.some((call) => call.command === "open_last_export_in_power_bi")).toBe(false);
});
