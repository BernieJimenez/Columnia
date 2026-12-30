import { expect, test, type Locator, type Page } from "@playwright/test";

import type { DatasetPreview, ExplorePanel, ExportResult } from "../src/bridge";
import { installTauriMock, recordedCalls } from "./support/tauri-mock";
import { openFromMore } from "./support/shell";

const dataset = {
  fileName: "ventas-e2e.csv",
  fileSizeBytes: 128,
  rowCount: 2,
  columnCount: 2,
  columns: [
    { name: "cliente", dataType: "String" },
    { name: "total", dataType: "Float64" },
  ],
  rows: [["Ana", "10"], ["Luis", "20"]],
} satisfies DatasetPreview;

const explore = {
  rowCount: dataset.rowCount,
  totalRowCount: dataset.rowCount,
  metric: { kind: "rows" },
  kpis: [{ kind: "count", column: null, value: dataset.rowCount }],
  categories: [{
    column: "cliente",
    bars: [{ value: "A", count: 2 }, { value: null, count: 1 }],
    otherCount: 0,
    distinctCount: 2,
  }],
  histogram: { column: "importe", bins: [{ lower: 0, upper: 10, count: 2 }, { lower: 10, upper: 20, count: 1 }], ignoredCount: 0, integer: false },
  trend: null,
  options: { categories: [], measures: [], metrics: [], dates: [], textDates: [] },
} satisfies ExplorePanel;

const exportResult = {
  fileName: "ventas-e2e-export.csv",
  fileSizeBytes: 128,
  format: "CSV",
  protectedColumnCount: 0,
  protectedColumns: [],
  replacedControlCellCount: 0,
} satisfies ExportResult;

async function installSyntheticTauriMock(page: Page, doubtfulHeader = false) {
  await installTauriMock(page, { dataset, explore, exportResult, doubtfulHeader });
}

async function tabTo(page: Page, target: Locator, description: string) {
  for (let index = 0; index < 160; index += 1) {
    await page.keyboard.press("Tab");
    if (await target.evaluate((element) => element === document.activeElement).catch(() => false)) return;
  }
  throw new Error(`No se pudo alcanzar con Tab: ${description}`);
}

async function activateWithKeyboard(
  page: Page,
  target: Locator,
  description: string,
  key: "Enter" | "Space" = "Enter",
) {
  await tabTo(page, target, description);
  await expect(target, `${description} debe recibir el foco de teclado`).toBeFocused();
  const focusState = await target.evaluate((element) => {
    const style = getComputedStyle(element);
    const bounds = element.getBoundingClientRect();
    return {
      outline: style.outlineStyle,
      outlineWidth: style.outlineWidth,
      boxShadow: style.boxShadow,
      fullyVisibleHorizontally: bounds.left >= -1 && bounds.right <= window.innerWidth + 1,
    };
  });
  expect(
    focusState.outline !== "none" && focusState.outlineWidth !== "0px" || focusState.boxShadow !== "none",
    `${description} debe mostrar el indicador de foco`,
  ).toBe(true);
  expect(
    focusState.fullyVisibleHorizontally,
    `${description} debe quedar visible al recibir foco, incluso con zoom o ventana estrecha`,
  ).toBe(true);
  await page.keyboard.press(key);
}

async function loadSyntheticDataset(page: Page, stopAt: "prepare" | "delivery" = "delivery") {
  await page.goto("/", { waitUntil: "commit" });
  await expect(page.locator("#app-title")).toBeVisible();

  await page.keyboard.press("Tab");
  const skipLink = page.getByRole("link", { name: "Saltar al contenido principal" });
  await expect(skipLink).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator("main#main-content")).toBeFocused();

  const selectDataset = page.getByRole("button", { name: "Elegir archivo" });
  await activateWithKeyboard(page, selectDataset, "Elegir archivo");

  const workflow = page.getByRole("navigation", { name: "Flujo de preparación de datos" });
  await expect(workflow.getByRole("button", { name: "Limpiar", exact: true })).toHaveAttribute("aria-current", "step");
  await expect(page.getByRole("heading", { name: "Limpia tus datos" })).toBeVisible();
  if (stopAt === "prepare") return;

  const continueToDelivery = page.getByRole("button", { name: "Continuar a Entregar" });
  await expect(continueToDelivery).toBeEnabled();
  await activateWithKeyboard(page, continueToDelivery, "Continuar a Entregar");
  const deliverStep = workflow.getByRole("button", { name: "Entregar", exact: true });
  await expect(deliverStep).toHaveAttribute("aria-current", "step");
  await expect(page.getByRole("heading", { name: "Guarda una copia" })).toBeVisible();
}

test.describe("CSP de producción (SEG-08)", () => {
  test("el recorrido completo no provoca ninguna violación de la CSP estricta", async ({ page }) => {
    await page.addInitScript(() => {
      const violations: string[] = [];
      Object.defineProperty(window, "__CSP_VIOLATIONS__", { value: violations });
      document.addEventListener("securitypolicyviolation", (event) => {
        // Playwright's own init scripts run as inline scripts the policy blocks;
        // they are not part of Columnia, whose inline script is hashed.
        if (event.effectiveDirective === "script-src-elem" && event.blockedURI === "inline") return;
        violations.push(`${event.effectiveDirective}: ${event.blockedURI || event.sample}`);
      });
    });
    await installSyntheticTauriMock(page);
    const response = await page.goto("/", { waitUntil: "commit" });
    const policy = response?.headers()["content-security-policy"] ?? "";
    expect(policy).toContain("style-src 'self'");
    expect(policy).not.toContain("unsafe-inline");

    await loadSyntheticDataset(page);
    // The stylesheet applied: the theme chosen by the inline script and the CSS.
    await expect(page.locator("html")).toHaveAttribute("data-resolved-theme", /.+/);
    expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe("system");
    expect(await page.locator("body").evaluate((body) => getComputedStyle(body).margin)).toBe("0px");
    const violations = await page.evaluate(() => (window as Window & { __CSP_VIOLATIONS__?: string[] }).__CSP_VIOLATIONS__ ?? []);
    expect(violations).toEqual([]);
  });
});

test.describe("recorrido cargado de accesibilidad", () => {
  test("devuelve el foco a Elegir archivo al cerrar la revisión de encabezados", async ({ page }) => {
    await installSyntheticTauriMock(page, true);
    await page.goto("/", { waitUntil: "commit" });
    await expect(page.locator("#app-title")).toBeVisible();
    const selectDataset = page.getByRole("button", { name: "Elegir archivo" });
    const headerReview = page.getByRole("dialog", { name: "Revisar encabezados de ventas-e2e.csv" });

    for (const close of ["Escape", "Cancelar"] as const) {
      await selectDataset.focus();
      await page.keyboard.press("Enter");
      await expect(headerReview).toBeVisible();
      if (close === "Escape") {
        await page.keyboard.press("Escape");
      } else {
        await headerReview.getByRole("button", { name: "Cancelar" }).focus();
        await page.keyboard.press("Enter");
      }
      await expect(headerReview).toBeHidden();
      await expect(selectDataset, `el foco debe volver tras cerrar con ${close}`).toBeFocused();
    }
  });

  test("mantiene el foco en la etapa nueva después de avanzar desde Limpiar con teclado", async ({ page }) => {
    await installSyntheticTauriMock(page);
    await loadSyntheticDataset(page, "prepare");

    // Closing the notice of the direct load keeps the focus in the stage.
    const dismiss = page.locator(".direct-load-notice").getByRole("button", { name: "Cerrar" });
    await activateWithKeyboard(page, dismiss, "Cerrar el aviso de lectura");
    await expect(dismiss).toHaveCount(0);
    await expect(page.locator(".workspace__stage")).toBeFocused();
    await activateWithKeyboard(page, page.getByRole("button", { name: "Continuar a Entregar" }), "Continuar a Entregar");
    await expect(page.getByRole("heading", { name: "Guarda una copia" })).toBeVisible();
    const focusState = await page.evaluate(() => {
      const active = document.activeElement;
      const stage = document.querySelector(".workspace__stage");
      return {
        focusedElement: active?.tagName ?? "none",
        focusedText: active?.textContent?.trim().slice(0, 60) ?? "",
        focusStayedInNewStage: Boolean(active && stage?.contains(active)),
      };
    });
    // Proposed fix: when the keyed stage changes, focus its h2 (tabIndex=-1) or
    // the destination stage container so removing the source CTA cannot drop focus to body.
    expect(focusState.focusStayedInNewStage, JSON.stringify(focusState)).toBe(true);
  });

  test("completa Cargar → Limpiar → Entregar con teclado y asocia el error ODBC al campo", async ({ page }) => {
    await installSyntheticTauriMock(page);
    await loadSyntheticDataset(page);

    // Entregar asks the destination first (2026-10-31).
    await page.getByRole("radio", { name: /^Otra base de datos/ }).check();
    const format = page.getByRole("combobox", { name: "Formato de exportación" });
    await format.selectOption("postgresql");
    // The guided form marks its first field (2026-11-02), once the person tries
    // to use the connection: an untouched form shows no error (2026-11-13).
    const connectionString = page.getByLabel("Servidor", { exact: true });
    const connectionError = page.getByRole("alert").filter({ hasText: "Completa la conexión con el servidor." });
    await expect(connectionError).toBeHidden();
    await expect(connectionString).not.toHaveAttribute("aria-invalid", "true");
    await activateWithKeyboard(page, page.getByRole("button", { name: "Analizar compatibilidad" }), "Analizar compatibilidad sin conexión");
    await expect(connectionError).toBeVisible();
    await expect(connectionString).toHaveAttribute("aria-invalid", "true");
    const errorId = await connectionError.getAttribute("id");
    expect(errorId).toBeTruthy();
    // AUD-050: the field also points at the form's own status (what is missing).
    await expect.poll(async () => (await connectionString.getAttribute("aria-describedby"))?.split(" ") ?? []).toContain(errorId!);
    const description = () => connectionString.evaluate((field) => (field.getAttribute("aria-describedby") ?? "")
      .split(" ")
      .map((id) => document.getElementById(id)?.textContent ?? "")
      .join(" "));
    await expect.poll(description).toContain("Completa la conexión con el servidor.");
    await expect.poll(description).toContain("Indica el servidor.");

    await page.getByRole("radio", { name: /^Archivo/ }).check();
    await format.selectOption("csv");
    const unvalidatedConfirmation = page.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" });
    await activateWithKeyboard(page, unvalidatedConfirmation, "Confirmar exportación sin validación", "Space");
    const exportButton = page.getByRole("button", { name: "Exportar CSV", exact: true });
    await expect(exportButton).toBeEnabled();
    await activateWithKeyboard(page, exportButton, "Exportar CSV");
    // The result takes the focus and the export button becomes «Exportar otra copia» (2026-11-13).
    await expect(page.getByRole("heading", { name: "Copia lista" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Copia lista" })).toBeFocused();
    await expect(page.getByRole("button", { name: "Exportar otra copia" })).toBeVisible();
    await expect(page.getByRole("region", { name: "Etapa Entregar" })).toContainText("ventas-e2e-export.csv");
    expect((await recordedCalls(page)).some((call) => call.command === "export_dataset")).toBe(true);
  });

  test("conserva el layout de Entregar al 200 % y a 320 píxeles CSS", async ({ page }) => {
    await installSyntheticTauriMock(page);
    await loadSyntheticDataset(page);

    const inspectHorizontalLayout = async (label: string) => {
      const metrics = await page.evaluate(() => {
        const root = document.documentElement;
        const body = document.body;
        const overflows = [...document.querySelectorAll<HTMLElement>("body *")]
          .filter((element) => {
            const style = getComputedStyle(element);
            if (style.display === "none" || style.visibility === "hidden") return false;
            const bounds = element.getBoundingClientRect();
            return bounds.width > 0 && (bounds.left < -1 || bounds.right > window.innerWidth + 1);
          })
          .slice(0, 8)
          .map((element) => ({
            tag: element.tagName,
            className: typeof element.className === "string" ? element.className : "",
            text: element.textContent?.trim().slice(0, 48) ?? "",
            left: Math.round(element.getBoundingClientRect().left),
            right: Math.round(element.getBoundingClientRect().right),
          }));
        return {
          viewportWidth: window.innerWidth,
          documentWidth: Math.max(root.scrollWidth, body.scrollWidth),
          overflow: Math.max(root.scrollWidth, body.scrollWidth) > window.innerWidth + 1,
          overflows,
        };
      });
      expect(metrics.overflow, `${label}: ${JSON.stringify(metrics)}`).toBe(false);
    };

    await page.evaluate(() => {
      document.documentElement.style.zoom = "2";
      document.documentElement.dataset.columniaZoom = "2";
    });
    await inspectHorizontalLayout("zoom 200 % · Entregar");
    const workflow = page.getByRole("navigation", { name: "Flujo de preparación de datos" });
    await page.locator(".more-menu > summary").click();
    await inspectHorizontalLayout("zoom 200 % · Más abierto");
    await page.keyboard.press("Escape");
    await openFromMore(page, "Gráficos");
    await expect(page.getByRole("button", { name: /^nulo/ })).toBeVisible();
    await inspectHorizontalLayout("zoom 200 % · Gráficos");
    await openFromMore(page, "Datos y análisis");
    await expect(page.getByRole("tab", { name: "Vista previa" })).toBeVisible();
    await inspectHorizontalLayout("zoom 200 % · Datos y análisis");
    await activateWithKeyboard(page, page.getByRole("button", { name: "Volver a Limpiar", exact: true }), "Volver a Limpiar");
    await expect(page.getByRole("heading", { name: "Limpia tus datos" })).toBeVisible();
    await inspectHorizontalLayout("zoom 200 % · Limpiar");
    const prepareAction = page.getByRole("button", { name: /^Aplicar \d+ cambios?$/ });
    const nextAction = page.getByRole("button", { name: "Continuar a Entregar" });
    await expect(prepareAction).toBeEnabled();
    await expect(nextAction).toBeEnabled();
    const [prepareBackground, nextBackground] = await Promise.all([
      prepareAction.evaluate((element) => getComputedStyle(element).backgroundColor),
      nextAction.evaluate((element) => getComputedStyle(element).backgroundColor),
    ]);
    expect(nextBackground).not.toBe(prepareBackground);
    // The menu was opened with the mouse: keep it off the button (hover has its own colours).
    await page.mouse.move(0, 0);
    await page.emulateMedia({ forcedColors: "active" });
    const readForcedColors = () => nextAction.evaluate((element) => {
      const systemButton = document.createElement("button");
      systemButton.style.backgroundColor = "ButtonFace";
      systemButton.style.color = "ButtonText";
      document.body.append(systemButton);
      const expected = getComputedStyle(systemButton);
      const actual = getComputedStyle(element);
      const result = {
        active: matchMedia("(forced-colors: active)").matches,
        background: actual.backgroundColor,
        foreground: actual.color,
        buttonFace: expected.backgroundColor,
        buttonText: expected.color,
      };
      systemButton.remove();
      return result;
    });
    // The button reaches the system colours through its colour transition:
    // retry the measurement until it settles instead of waiting a fixed time.
    await expect(async () => {
      const forcedColorsStyle = await readForcedColors();
      expect(forcedColorsStyle.active).toBe(true);
      expect(forcedColorsStyle.background).toBe(forcedColorsStyle.buttonFace);
      expect(forcedColorsStyle.foreground).toBe(forcedColorsStyle.buttonText);
    }).toPass();
    await page.emulateMedia({ forcedColors: "none" });

    await page.evaluate(() => {
      document.documentElement.style.zoom = "1";
      delete document.documentElement.dataset.columniaZoom;
    });
    await page.setViewportSize({ width: 320, height: 900 });
    await inspectHorizontalLayout("viewport de 320 píxeles CSS · Limpiar");
    await page.locator(".more-menu > summary").click();
    await inspectHorizontalLayout("viewport de 320 píxeles CSS · Más abierto");
    await page.keyboard.press("Escape");
    for (const view of ["Gráficos", "Datos y análisis"]) {
      await openFromMore(page, view);
      await inspectHorizontalLayout(`viewport de 320 píxeles CSS · ${view}`);
    }
    await workflow.getByRole("button", { name: "Limpiar", exact: true }).click();
    await activateWithKeyboard(page, page.getByRole("button", { name: "Continuar a Entregar" }), "Continuar a Entregar · 320 px");
    await expect(page.getByRole("heading", { name: "Guarda una copia" })).toBeVisible();
    await inspectHorizontalLayout("viewport de 320 píxeles CSS · Entregar");
  });
});
