import { chromium } from "@playwright/test";
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const portArgumentIndex = process.argv.indexOf("--port");
const port = portArgumentIndex >= 0 ? Number(process.argv[portArgumentIndex + 1]) : 9222;
const requestFileArgumentIndex = process.argv.indexOf("--request-file");
const requestFile = requestFileArgumentIndex >= 0 ? resolve(process.argv[requestFileArgumentIndex + 1]) : null;
const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const datasetPathArgumentIndex = process.argv.indexOf("--dataset-path");
const requestedDatasetPath = datasetPathArgumentIndex >= 0
  ? process.argv[datasetPathArgumentIndex + 1]
  : null;
const expectedRowCountArgumentIndex = process.argv.indexOf("--expected-row-count");
const expectedRowCount = expectedRowCountArgumentIndex >= 0
  ? Number(process.argv[expectedRowCountArgumentIndex + 1])
  : null;
const sourcePath = requestedDatasetPath
  ? resolve(requestedDatasetPath)
  : resolve(projectRoot, "fixtures", "automation", "input.csv");
const sourceFileName = basename(sourcePath);
// --prepare-flow drives the real UI with the given dataset: import, open the
// Limpiar proposal, apply it and time get_app_info meanwhile (T10-16).
const prepareFlow = process.argv.includes("--prepare-flow");
const helperTimeoutMs = 100_000;
const probeTimeoutMs = 150_000;
const analysisTimeoutMs = 600_000;

if (!Number.isInteger(port) || port < 1024 || port > 65535) {
  console.log(JSON.stringify({ status: "failed", phase: "native_selectors_invalid_port" }));
  process.exit(1);
}

let browser;
let temporaryDirectory;

function sleep(milliseconds) {
  return new Promise((resolvePromise) => setTimeout(resolvePromise, milliseconds));
}

async function requestNativeDialog(mode, targetPath, extra = {}) {
  if (!requestFile) throw new Error("native_dialog_driver_missing");
  const requestId = `${Date.now()}-${Math.random().toString(16).slice(2)}`;
  writeFileSync(requestFile, JSON.stringify({ requestId, mode, targetPath, ...extra, status: "pending" }), "utf8");
  const deadline = Date.now() + helperTimeoutMs;
  try {
    while (Date.now() < deadline) {
      try {
        const response = JSON.parse(readFileSync(requestFile, "utf8"));
        if (response.requestId === requestId && response.status === "passed") return response;
        if (response.requestId === requestId && response.status === "failed") {
          const error = new Error(`${mode}_${response.errorCode ?? "native_dialog_driver_failed"}`);
          error.diagnostics = Array.isArray(response.diagnostics) ? response.diagnostics : [];
          throw error;
        }
      } catch (error) {
        if (error instanceof SyntaxError || error?.code === "ENOENT") {
          await sleep(150);
          continue;
        }
        throw error;
      }
      await sleep(150);
    }
    throw new Error("native_dialog_driver_timeout");
  } finally {
    try { unlinkSync(requestFile); } catch {}
  }
}

function withTimeout(promise, timeoutMs, errorCode) {
  let timeout;
  const timeoutPromise = new Promise((_, reject) => {
    timeout = setTimeout(() => reject(new Error(errorCode)), timeoutMs);
  });
  return Promise.race([promise, timeoutPromise]).finally(() => clearTimeout(timeout));
}

async function invoke(page, command, args = {}) {
  return page.evaluate(async ({ command: currentCommand, args: currentArgs }) => {
    const internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== "function") {
      throw new Error("tauri_ipc_unavailable");
    }
    const invokeArgs = { ...currentArgs };
    if ((currentCommand === "export_dataset" || currentCommand === "export_dataset_to_database"
      || currentCommand === "load_dataset_selection")
      && invokeArgs.onProgress === null) {
      const callbackId = internals.transformCallback(() => {}, false);
      invokeArgs.onProgress = `__CHANNEL__:${callbackId}`;
    }
    return internals.invoke(currentCommand, invokeArgs);
  }, { command, args });
}

async function invokeWithNativeDialog(page, command, args, mode, targetPath) {
  await page.bringToFront();
  const driver = requestNativeDialog(mode, targetPath);
  const invocation = invoke(page, command, args);
  const [result] = await withTimeout(Promise.all([invocation, driver]), helperTimeoutMs, "native_dialog_timeout");
  // rfd closes the Win32 modal asynchronously after the command resolves.
  // Give that window a bounded teardown interval before the next native
  // command, otherwise the following dialog can be created disabled.
  await sleep(750);
  return result;
}

// T10-05: answer the native confirmation of a remote connection like a person
// would. Cancelling must reject before any ODBC call; accepting must reach the
// driver. The target is a closed local port, so no data leaves the machine.
const remoteConfirmationTitle = "Confirmar conexión remota";
const remoteNotConfirmedMessage = "no se confirmó el destino";
const remoteProbeSecret = "probe-secret-T10-05";

async function answerRemoteConfirmation(page, target, button) {
  await page.bringToFront();
  const driver = requestNativeDialog("message", "", { title: remoteConfirmationTitle, button });
  const startedAt = performance.now();
  const invocation = invoke(page, "test_database_connection", { target }).then(
    (value) => ({ ok: true, value }),
    (error) => ({ ok: false, error: String(error?.message ?? error) }),
  );
  let settled = null;
  void invocation.then((value) => { settled = value; });
  try {
    await withTimeout(driver, helperTimeoutMs, "native_message_timeout");
  } catch (error) {
    // Name the IPC outcome (never the message, which may echo the target).
    const state = settled === null ? "pending" : settled.ok ? "resolved" : "rejected";
    const confirmation = settled && !settled.ok && settled.error.includes(remoteNotConfirmedMessage);
    const failure = new Error(`${error.message}_ipc_${state}${confirmation ? "_not_confirmed" : ""}`);
    if (settled && !settled.ok) {
      failure.diagnostics = [settled.error.replaceAll(remoteProbeSecret, "[redactado]").slice(0, 200)];
    }
    throw failure;
  }
  const outcome = await withTimeout(invocation, helperTimeoutMs, "remote_connection_timeout");
  await sleep(750);
  return { ...outcome, elapsedMs: Math.round(performance.now() - startedAt) };
}

async function runRemoteConfirmationFlow(page) {
  const target = {
    kind: "sqlserver",
    connection: {
      driver: "ODBC Driver 18 for SQL Server",
      server: "tcp:127.0.0.1,9",
      port: "",
      database: "columnia_probe",
      authentication: "password",
      user: "probe",
      password: remoteProbeSecret,
      trustServerCertificate: false,
      allowUnencrypted: false,
    },
    schema: "dbo",
    table: "columnia_t10_05_probe",
    tablePolicy: "create_only",
  };
  const cancelled = await answerRemoteConfirmation(page, target, "Cancelar");
  if (cancelled.ok || !cancelled.error.includes(remoteNotConfirmedMessage)) {
    throw new Error("remote_cancel_did_not_block_connection");
  }
  const confirmed = await answerRemoteConfirmation(page, target, "Conectar");
  if (confirmed.ok || confirmed.error.includes(remoteNotConfirmedMessage)) {
    throw new Error("remote_confirm_did_not_reach_driver");
  }
  if ([cancelled.error, confirmed.error].some((message) => message.includes(remoteProbeSecret))) {
    throw new Error("remote_error_leaked_secret");
  }
  return {
    cancelRejectedBeforeDriver: true,
    cancelElapsedMs: cancelled.elapsedMs,
    confirmReachedDriver: true,
    confirmElapsedMs: confirmed.elapsedMs,
    secretsInErrors: false,
  };
}

function forbiddenFields(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return [];
  return Object.keys(value).filter((key) => /path|filepath|sourcepath/i.test(key));
}

function validSource(source, expectedFileName = sourceFileName) {
  return Boolean(source)
    && source.format === "csv"
    && source.fileName === expectedFileName
    && Number.isInteger(source.fileSizeBytes)
    && source.fileSizeBytes > 0
    && Array.isArray(source.sheets)
    && source.sheets.length === 0
    && forbiddenFields(source).length === 0;
}

function validDatasetPreview(preview, source) {
  return Boolean(preview)
    && preview.fileName === source.fileName
    && preview.fileSizeBytes === source.fileSizeBytes
    && Number.isInteger(preview.rowCount)
    && preview.rowCount > 0
    && (expectedRowCount === null || preview.rowCount === expectedRowCount)
    && Number.isInteger(preview.columnCount)
    // QA-54: any dataset passed with --dataset-path, not only a 4-column one.
    && preview.columnCount > 0
    && Array.isArray(preview.columns)
    && preview.columns.length === preview.columnCount
    && Array.isArray(preview.rows)
    && preview.rows.length > 0
    && forbiddenFields(preview).length === 0;
}

function validRecipe(recipe) {
  return Boolean(recipe)
    && (recipe.version === 1 || recipe.version === 2)
    && recipe.name === "Native selector probe"
    && typeof recipe.savedAt === "string"
    && recipe.recipe
    && Array.isArray(recipe.recipe.renames)
    && recipe.recipe.renames.length === 0
    && forbiddenFields(recipe).length === 0;
}

function validRoundTripSource(source, format, fileName) {
  if (!source
    || source.format !== format
    || source.fileName !== fileName
    || !Number.isInteger(source.fileSizeBytes)
    || source.fileSizeBytes <= 0
    || !Array.isArray(source.sheets)
    || forbiddenFields(source).length > 0) {
    return false;
  }
  if (format === "excel") {
    return source.sheets.length > 0
      && typeof source.defaultSheetId === "string"
      && source.sheets.some((sheet) => sheet.id === source.defaultSheetId);
  }
  return source.sheets.length === 0 && source.defaultSheetId === null;
}

function validRoundTripDataset(dataset, fileName) {
  const expectedRows = [
    ["1", "probe-a"],
    ["2", "probe-b"],
  ];
  return Boolean(dataset)
    && dataset.fileName === fileName
    && dataset.rowCount === 2
    && dataset.columnCount === 2
    && Array.isArray(dataset.columns)
    && dataset.columns.map((column) => column.name).join(",") === "id,value"
    && Array.isArray(dataset.rows)
    && expectedRows.every((expectedRow, rowIndex) => {
      const row = dataset.rows[rowIndex];
      return Array.isArray(row) && expectedRow.every((expectedCell, columnIndex) => {
        const actualCell = row[columnIndex];
        return actualCell === expectedCell
          || (/^\d+$/.test(expectedCell)
            && typeof actualCell === "string"
            && actualCell.replace(/\.0+$/, "") === expectedCell);
      });
    })
    && forbiddenFields(dataset).length === 0;
}

async function exportRoundTripFormat(page, format, targetPath) {
  const exported = await invokeWithNativeDialog(
    page,
    "export_dataset",
    {
      format,
      qualityRules: [],
      allowUnvalidated: true,
      privacyMode: "none",
      onProgress: null,
    },
    "save",
    targetPath,
  );
  if (!exported
    || !Number.isInteger(exported.fileSizeBytes)
    || exported.fileSizeBytes <= 0
    || !existsSync(targetPath)
    || statSync(targetPath).size !== exported.fileSizeBytes
    || forbiddenFields(exported).length > 0) {
    throw new Error(`${format}_export_invalid`);
  }

  const fileName = basename(targetPath);
  let source = await invokeWithNativeDialog(
    page,
    "pick_dataset_source",
    {},
    "open",
    targetPath,
  );
  if (format === "excel" && source) {
    const sheets = await invoke(page, "inspect_workbook_sheets", {
      selectionId: source.selectionId,
    });
    source = {
      ...source,
      sheets: Array.isArray(sheets) ? sheets : [],
      defaultSheetId: source.defaultSheetId ?? sheets?.[0]?.id ?? null,
    };
  }
  if (!validRoundTripSource(source, format, fileName)) {
    throw new Error(`${format}_source_invalid`);
  }

  const dataset = await invoke(page, "load_dataset_selection", {
    selectionId: source.selectionId,
    sheetId: format === "excel" ? source.defaultSheetId : null,
    headerMode: format === "parquet" ? null : "firstRow",
    onProgress: null,
  });
  if (!validRoundTripDataset(dataset, fileName)) {
    throw new Error(`${format}_load_invalid:${JSON.stringify({
      fileName: dataset?.fileName ?? null,
      rowCount: dataset?.rowCount ?? null,
      columnCount: dataset?.columnCount ?? null,
      columns: Array.isArray(dataset?.columns) ? dataset.columns.map((column) => column.name) : null,
      rows: Array.isArray(dataset?.rows) ? dataset.rows.slice(0, 2) : null,
    })}`);
  }

  return {
    format,
    fileName,
    sizeBytes: source.fileSizeBytes,
    sheetCount: source.sheets.length,
    rowCount: dataset.rowCount,
    columnCount: dataset.columnCount,
    schema: dataset.columns.map((column) => column.name),
    valuesVerified: true,
  };
}

async function findPage() {
  const deadline = Date.now() + probeTimeoutMs;
  while (Date.now() < deadline) {
    const pages = browser.contexts().flatMap((context) => context.pages());
    for (const page of pages) {
      try {
        const ready = await page.evaluate(() => Boolean(
          window.__TAURI_INTERNALS__ && document.querySelector("#app-title"),
        ));
        if (ready) return page;
      } catch {
        // The WebView2 target may still be navigating.
      }
    }
    await sleep(250);
  }
  throw new Error("native_selectors_page_timeout");
}

async function runLargeDatasetBenchmark(page, source) {
  const recipe = {
    renames: [{ from: "amount", to: "total" }],
    casts: [],
    dateParses: [],
    filters: [],
    calculatedColumn: null,
    findReplace: null,
    keepColumns: null,
    splitColumn: null,
    mergeColumns: null,
    outlierTreatments: [],
    groupSummary: null,
    contactNormalizations: [],
    textExtractions: [],
  };
  const timedInvoke = async (command, args) => {
    const startedAt = performance.now();
    const result = await invoke(page, command, args);
    return {
      result,
      durationMs: Number((performance.now() - startedAt).toFixed(2)),
    };
  };

  const loaded = await timedInvoke("load_dataset_selection", {
    selectionId: source.selectionId,
    sheetId: null,
    headerMode: null,
    onProgress: null,
  });
  if (!validDatasetPreview(loaded.result, source)) throw new Error("large_dataset_load_invalid");

  const paged = await timedInvoke("get_dataset_page", { offset: 0, limit: 50 });
  if (!paged.result
    || paged.result.offset !== 0
    || !Array.isArray(paged.result.rows)
    || paged.result.rows.length === 0
    || paged.result.rows.length > 50
    || paged.result.rows.some((row) => !Array.isArray(row) || row.length !== loaded.result.columnCount)
    || forbiddenFields(paged.result).length > 0) {
    throw new Error("large_dataset_page_invalid");
  }

  const transformed = await timedInvoke("apply_transform_recipe", { recipe });
  if (!transformed.result
    || transformed.result.changed !== true
    || transformed.result.dataset?.rowCount !== loaded.result.rowCount
    || transformed.result.dataset?.columnCount !== loaded.result.columnCount
    || transformed.result.dataset?.columns?.some((column) => column.name === "amount")
    || !transformed.result.dataset?.columns?.some((column) => column.name === "total")
    || forbiddenFields(transformed.result).length > 0) {
    throw new Error("large_dataset_transform_invalid");
  }

  const exported = await timedInvoke("probe_export_dataset", {
    format: "csv",
    qualityRules: [],
    allowUnvalidated: true,
  });
  if (!exported.result
    || exported.result.format !== "CSV"
    || !Number.isInteger(exported.result.fileSizeBytes)
    || exported.result.fileSizeBytes <= 0
    || forbiddenFields(exported.result).length > 0) {
    throw new Error("large_dataset_export_invalid");
  }

  return {
    requested: true,
    fileName: source.fileName,
    sizeBytes: source.fileSizeBytes,
    rowCount: loaded.result.rowCount,
    columnCount: loaded.result.columnCount,
    loadDurationMs: loaded.durationMs,
    pageDurationMs: paged.durationMs,
    transformDurationMs: transformed.durationMs,
    exportDurationMs: exported.durationMs,
    exportedSizeBytes: exported.result.fileSizeBytes,
    interactions: [
      "pick_dataset_source",
      "load_dataset_selection",
      "get_dataset_page",
      "apply_transform_recipe",
      "probe_export_dataset",
    ],
  };
}

async function selectDatasetFromApp(page, targetPath) {
  const button = page.getByRole("button", { name: "Elegir archivo" });
  await button.waitFor({ state: "visible", timeout: probeTimeoutMs });
  await withTimeout(Promise.all([
    requestNativeDialog("open", targetPath),
    button.click(),
  ]), helperTimeoutMs, "native_dialog_timeout");
  await sleep(750);
}

function importDialogFor(page, targetPath) {
  const fileName = basename(targetPath).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return page.getByRole("dialog", { name: new RegExp(`de ${fileName}$`) });
}

async function prepareReusableTaskInApp(page, taskId) {
  await page.locator("details.reusable-task-panel > summary").click();
  const taskSelect = page.locator("#reusable-task-select");
  await taskSelect.waitFor({ state: "visible", timeout: probeTimeoutMs });
  await taskSelect.locator('option[value="' + taskId + '"]').waitFor({ state: "attached", timeout: probeTimeoutMs });
  await taskSelect.selectOption(taskId);
  await page.getByRole("heading", { name: "Configuración que se reutilizará" })
    .waitFor({ state: "visible", timeout: probeTimeoutMs });
  await page.getByRole("button", { name: "Usar en la próxima importación" }).click();
  await page.getByRole("button", { name: "Se usará en la próxima importación" })
    .waitFor({ state: "visible", timeout: probeTimeoutMs });
}

async function runReusableTaskFlow(page, emptyRecipe) {
  const compatiblePath = join(temporaryDirectory, "native-reusable-compatible.csv");
  const mismatchedPath = join(temporaryDirectory, "native-reusable-mismatched.csv");
  writeFileSync(compatiblePath, "id,value\n1,probe-a\n2,probe-b\n", "utf8");
  writeFileSync(mismatchedPath, "id,value,extra\n1,probe-a,x\n2,probe-b,y\n", "utf8");
  let taskId = null;
  let outcome;
  try {
    const source = await invokeWithNativeDialog(page, "pick_dataset_source", {}, "open", compatiblePath);
    if (!validSource(source, basename(compatiblePath))) throw new Error("reusable_task_profile_source_invalid");
    const dataset = await invoke(page, "load_dataset_selection", {
      selectionId: source.selectionId, sheetId: null, headerMode: "firstRow", onProgress: null,
    });
    if (!validRoundTripDataset(dataset, source.fileName)) throw new Error("reusable_task_profile_dataset_invalid");
    const importProfile = {
      version: 1, format: "csv", headerMode: "firstRow",
      dateConvention: "unresolved", numberConvention: "unresolved",
      schema: dataset.columns.map(({ name, dataType }) => ({ name, dataType })),
    };
    const taskName = "Native reusable task " + Date.now();
    const recipe = {
      version: 2, name: taskName, savedAt: new Date().toISOString(),
      recipe: { ...emptyRecipe, renames: [{ from: "value", to: "label" }] },
      sourceSchema: importProfile.schema,
    };
    const savedTask = await invoke(page, "save_reusable_task", {
      taskId: null,
      task: { version: 1, name: taskName, importProfile, recipe, qualityRules: [], outputFormat: "csv", privacyMode: "none" },
    });
    if (!savedTask || typeof savedTask.id !== "string" || savedTask.name !== taskName) {
      throw new Error("reusable_task_save_invalid");
    }
    taskId = savedTask.id;

    await page.reload({ waitUntil: "domcontentloaded", timeout: probeTimeoutMs });
    await page.locator("#app-title").waitFor({ state: "visible", timeout: probeTimeoutMs });
    await prepareReusableTaskInApp(page, taskId);
    // The unified preflight reports a saved-profile mismatch inside the import
    // dialog after "Revisar esquema", before any dataset is activated.
    await selectDatasetFromApp(page, mismatchedPath);
    const mismatchImport = importDialogFor(page, mismatchedPath);
    await mismatchImport.getByRole("button", { name: "Revisar esquema" }).click({ timeout: probeTimeoutMs });
    const mismatchAlert = mismatchImport.getByRole("alert")
      .filter({ hasText: "El esquema no coincide con el perfil guardado." });
    await mismatchAlert.waitFor({ state: "visible", timeout: probeTimeoutMs });
    const mismatchAlertText = await mismatchAlert.innerText();
    if (!mismatchAlertText.includes("extra")) {
      const error = new Error("reusable_task_mismatch_details_invalid");
      error.diagnostics = [mismatchAlertText.slice(0, 400)];
      throw error;
    }
    await mismatchImport.getByRole("button", { name: "Importar con esquema nuevo" })
      .waitFor({ state: "visible", timeout: probeTimeoutMs });
    await mismatchImport.getByRole("button", { name: "Cancelar", exact: true }).click();
    await mismatchImport.waitFor({ state: "hidden", timeout: probeTimeoutMs });

    await page.reload({ waitUntil: "domcontentloaded", timeout: probeTimeoutMs });
    await page.locator("#app-title").waitFor({ state: "visible", timeout: probeTimeoutMs });
    await prepareReusableTaskInApp(page, taskId);
    await selectDatasetFromApp(page, compatiblePath);
    const compatibleImport = importDialogFor(page, compatiblePath);
    await compatibleImport.getByRole("button", { name: "Revisar esquema" }).click({ timeout: probeTimeoutMs });
    await compatibleImport.getByRole("button", { name: "Cargar archivo" }).click({ timeout: probeTimeoutMs });
    await page.locator(".workspace--prepare").waitFor({ state: "visible", timeout: probeTimeoutMs });
    outcome = {
      taskSavedAndReopened: true,
      mismatchRequiredConfirmation: true,
      mismatchDetailsVerified: true,
      compatibleTaskAutoApplied: true,
      compatibleImportFile: basename(compatiblePath),
      recipeDraftLoaded: true,
    };
  } finally {
    if (taskId) await invoke(page, "delete_reusable_task", { taskId });
  }
  return { ...outcome, syntheticTaskRemoved: true };
}

async function runPrepareFlow(page) {
  try {
    return await runPrepareFlowSteps(page);
  } catch (error) {
    // SEG-12: the screenshot shows the user's cells, so it is only kept in the
    // opt-in COLUMNIA_PROBE_SCREENSHOT_DIR, never left in %TEMP%.
    const screenshotDirectory = process.env.COLUMNIA_PROBE_SCREENSHOT_DIR;
    const screenshot = screenshotDirectory ? join(screenshotDirectory, "prepare-flow-failure.png") : "not-captured";
    await capturePhase(page, "prepare-flow-failure");
    const headings = await page.getByRole("heading").allInnerTexts().catch(() => []);
    const alerts = await page.getByRole("alert").allInnerTexts().catch(() => []);
    const state = await page.evaluate(() => ({
      busy: [...document.querySelectorAll("[aria-busy]")].map((element) => `${element.tagName}:${element.getAttribute("aria-busy")}`),
      busyReasons: document.querySelector("[data-busy-reasons]")?.getAttribute("data-busy-reasons") ?? null,
      disabled: [...document.querySelectorAll("button:disabled")].map((button) => button.textContent?.trim()).filter(Boolean),
      progress: [...document.querySelectorAll("[role='progressbar'], [role='status']")].map((element) => element.textContent?.trim()).filter(Boolean),
    })).catch(() => null);
    const wrapped = new Error(error instanceof Error ? error.message : String(error));
    wrapped.diagnostics = [
      `screenshot:${screenshot}`,
      `headings:${headings.join(" | ")}`,
      `alerts:${alerts.join(" | ")}`,
      `state:${JSON.stringify(state)}`,
    ];
    throw wrapped;
  }
}

/** The rows «Así quedarán tus datos» shows, as [cell or null]; null when the table is not there (very large files). */
async function readCleanedPreview(page) {
  const table = page.locator(".cleaned-preview:not([aria-busy]) table");
  if (await page.locator(".cleaned-preview").count() === 0) return null;
  await table.waitFor({ state: "visible", timeout: analysisTimeoutMs });
  return table.evaluate((element) => [...element.querySelectorAll("tbody tr")].map((row) => [...row.querySelectorAll("td")].map((cell) => {
    if (cell.querySelector(".null-value")) return null;
    const copy = cell.cloneNode(true);
    copy.querySelectorAll(".visually-hidden").forEach((hidden) => hidden.remove());
    return copy.textContent.trim();
  })));
}

/** The previewed rows must be, in order, rows of the cleaned dataset: the table never promises something else. */
async function previewedRowsAreApplied(page, previewed) {
  const limit = 200;
  let next = 0;
  // The examples are the rows that change, which can be anywhere in the file.
  for (let offset = 0; next < previewed.length; offset += limit) {
    const { rows } = await invoke(page, "get_dataset_page", { offset, limit });
    for (const row of rows) {
      if (next < previewed.length && JSON.stringify(row.map((cell) => cell?.trim() ?? null)) === JSON.stringify(previewed[next])) next += 1;
    }
    if (rows.length < limit) break;
  }
  return next === previewed.length;
}

// RV17: check «Rellenar», wait for the engine's simulation and keep what it
// announces per column (column and cells; the value only in a local
// screenshot), then leave the default selection as it was.
async function readFillPreview(page) {
  const fill = page.getByRole("checkbox", { name: /^Rellenar / });
  if ((await fill.count()) === 0) return null;
  await fill.check();
  const title = page.locator("label[for='prepare-item-impute']");
  await page.getByRole("checkbox", { name: /^Rellenar (\d|valores vacíos: no queda)/ })
    .waitFor({ state: "visible", timeout: analysisTimeoutMs });
  const toggle = page.getByRole("button", { name: /^Ver antes y después: Rellenar/ });
  const columns = [];
  if (await toggle.isVisible().catch(() => false)) {
    await toggle.click();
    for (const row of await page.locator("#prepare-detail-impute tbody tr").all()) {
      const cells = await row.locator("td, th").allInnerTexts();
      columns.push({ column: cells[0], cells: cells[2]?.split(" · ").at(-1) ?? null });
    }
    await capturePhase(page, "prepare-fill-preview");
    await toggle.click();
  }
  const announced = (await title.innerText()).trim();
  await fill.uncheck();
  return { title: announced, columns };
}

// Joining spellings comes unchecked. Check it, read the whole list the person
// decides on and leave it checked, so the plan applies it with the rest.
async function readVariants(page) {
  const box = page.locator("#prepare-item-variants");
  if ((await box.count()) === 0) return null;
  if (await box.isChecked()) throw new Error("variants_checked_by_default");
  await page.locator("[aria-controls='prepare-detail-variants']").click();
  const rows = [];
  for (const row of await page.locator("#prepare-detail-variants tbody tr").all()) {
    const [column, , after] = await row.locator("th, td").allInnerTexts();
    // `textContent` keeps «2500  rpm» with its two spaces, which is the spelling.
    const from = await row.locator("td").first().textContent();
    rows.push({ column, from: from.trim(), to: after.split(" · ")[0], cells: countIn(after.split(" · ").at(-1)) });
  }
  await box.check();
  await capturePhase(page, "3-unir-valores");
  return { rows, cellsBefore: await cellsWith(page, rows) };
}

// The columns of numbers with a few texts: unchecked by default; checking the
// row turns exactly the announced texts into nulls.
async function readTextNumbers(page) {
  const box = page.locator("#prepare-item-textNumbers");
  if ((await box.count()) === 0) return null;
  if (await box.isChecked()) throw new Error("text_numbers_checked_by_default");
  await page.locator("[aria-controls='prepare-detail-textNumbers']").click();
  const columns = new Set(await page.locator("#prepare-detail-textNumbers tbody th").allInnerTexts());
  const title = await page.locator("label[for='prepare-item-textNumbers']").innerText();
  await box.check();
  await capturePhase(page, "3-numeros-con-textos");
  return { columns: [...columns], texts: countIn(title.match(/([\d.,]+) textos?$/)?.[1] ?? "") };
}

/** How many cells still hold one of the listed spellings. */
async function cellsWith(page, rows) {
  let total = 0;
  for (const column of new Set(rows.map((row) => row.column))) {
    const spellings = new Set(rows.filter((row) => row.column === column).map((row) => row.from));
    const quoted = `"${column.replaceAll('"', '""')}"`;
    // One question per spelling: grouping the column would stop at 200 values.
    // Before trimming, a cell may carry a space on either side and counts too.
    for (const spelling of [...spellings].flatMap((text) => [text, ` ${text}`, `${text} `, ` ${text} `])) {
      const answer = await invoke(page, "query_dataset", {
        query: `SELECT COUNT(*) AS total FROM dataset WHERE ${quoted} = '${spelling.replaceAll("'", "''")}'`,
        engine: "polars",
      });
      total += Number(answer.rows[0]?.[0] ?? 0);
    }
  }
  return total;
}

const countIn = (text) => Number(String(text).replace(/[^\d]/g, ""));

async function columnTypes(page) {
  const answer = await invoke(page, "query_dataset", { query: "SELECT * FROM dataset LIMIT 1", engine: "polars" });
  return Object.fromEntries(answer.columns.map((column) => [column.name, column.dataType]));
}

function checksOfVariants(checks, { rows, cellsBefore }, cellsAfter) {
  checks.push({
    change: "variants",
    announced: rows.reduce((total, row) => total + row.cells, 0),
    applied: cellsBefore - cellsAfter,
  });
  checks.push({ change: "variants-left", announced: 0, applied: cellsAfter });
}

async function gapsIn(page, column) {
  const quoted = `"${column.replaceAll('"', '""')}"`;
  const answer = await invoke(page, "query_dataset", {
    query: `SELECT COUNT(*) AS total, COUNT(${quoted}) AS present FROM dataset`,
    engine: "polars",
  });
  return Number(answer.rows[0][0]) - Number(answer.rows[0][1]);
}

/**
 * RV21 / QA-02: what the proposal announced is what the engine applied,
 * measured on the resulting data rather than on the engine's own counters.
 * The default selection leaves «Rellenar» unchecked, so the gaps left in each
 * announced column after applying are exactly the cells it would fill.
 */
async function announcedVersusApplied(page, { proposal, fillPreview, typesBefore, resultText }) {
  const checks = [];
  const duplicates = proposal.find((label) => /^Quitar [\d.,]+ filas? duplicadas?$/.test(label));
  if (duplicates) {
    const rows = resultText.match(/Filas ([\d.,]+) → ([\d.,]+)/);
    checks.push({
      change: "duplicates",
      announced: countIn(duplicates),
      applied: rows ? countIn(rows[1]) - countIn(rows[2]) : null,
    });
  }
  const types = proposal.find((label) => /^Convertir (\d+ columnas?|«.*») a número$/.test(label));
  if (types) {
    const typesAfter = await columnTypes(page);
    checks.push({
      change: "types",
      // A single column is announced by its name, not by a figure.
      announced: types.startsWith("Convertir «") ? 1 : countIn(types),
      applied: Object.entries(typesAfter)
        .filter(([name, type]) => typesBefore[name] === "str" && /^(i|u|f)\d+$/.test(type)).length,
    });
  }
  const dates = proposal.find((label) => /^Convertir (\d+ columnas?|«.*») a fecha$/.test(label));
  if (dates) {
    const typesAfter = await columnTypes(page);
    checks.push({
      change: "dates",
      // A single column is announced by its name, not by a figure.
      announced: dates.startsWith("Convertir «") ? 1 : countIn(dates),
      applied: Object.entries(typesAfter)
        .filter(([name, type]) => typesBefore[name] === "str" && /^(date|datetime)/.test(type)).length,
    });
  }
  for (const fill of fillPreview?.columns ?? []) {
    checks.push({ change: `fill:${fill.column}`, announced: countIn(fill.cells), applied: await gapsIn(page, fill.column) });
  }
  return checks;
}

// The IPC takes connection fields, not a string: the session's connection
// string (Driver, Server, Database, Uid, Pwd, Trusted_Connection,
// TrustServerCertificate) is split here with the ODBC grammar of braces.
function connectionFromOdbcString(text) {
  const attributes = new Map();
  for (let index = 0; index < text.length;) {
    const equals = text.indexOf("=", index);
    if (equals < 0) break;
    const key = text.slice(index, equals).trim().toLowerCase();
    let value = "";
    index = equals + 1;
    if (text[index] === "{") {
      index += 1;
      while (index < text.length) {
        if (text[index] === "}" && text[index + 1] === "}") { value += "}"; index += 2; }
        else if (text[index] === "}") { index += 1; break; }
        else { value += text[index]; index += 1; }
      }
      index = text.indexOf(";", index) < 0 ? text.length : text.indexOf(";", index) + 1;
    } else {
      const end = text.indexOf(";", index);
      value = text.slice(index, end < 0 ? text.length : end);
      index = end < 0 ? text.length : end + 1;
    }
    attributes.set(key, value);
  }
  const windows = (attributes.get("trusted_connection") ?? "").toLowerCase() === "yes";
  return {
    driver: attributes.get("driver") ?? "",
    server: attributes.get("server") ?? "",
    port: "",
    database: attributes.get("database") ?? "",
    authentication: windows ? "windows" : "password",
    user: windows ? "" : attributes.get("uid") ?? "",
    password: windows ? "" : attributes.get("pwd") ?? "",
    trustServerCertificate: (attributes.get("trustservercertificate") ?? "").toLowerCase() === "yes",
    allowUnencrypted: false,
  };
}

// RV18: with COLUMNIA_PROBE_ODBC (a SQL Server connection string without
// secrets, e.g. Trusted_Connection), deliver the prepared dataset through the
// real IPC so the created table's column types can be checked afterwards.
async function readDatabaseDelivery(page) {
  const odbcString = process.env.COLUMNIA_PROBE_ODBC;
  if (!odbcString) return null;
  const target = { kind: "sqlserver", connection: connectionFromOdbcString(odbcString), schema: "dbo", table: "columnia_rv18", tablePolicy: "replace" };
  const connection = await answerRemoteConfirmation(page, target, "Conectar");
  if (!connection.ok) return { status: "connection_failed", error: connection.error.slice(0, 200) };
  const preflight = await invoke(page, "preflight_database_export", { target, privacyMode: "none" });
  if (!preflight.ready) {
    return { status: "preflight_blocked", issues: preflight.issues.map((issue) => `${issue.severity}: ${issue.message}`) };
  }
  const startedAt = performance.now();
  const delivered = await invoke(page, "export_dataset_to_database", {
    target, qualityRules: [], allowUnvalidated: true, privacyMode: "none", onProgress: null,
  });
  return { status: "exported", table: delivered.fileName, format: delivered.format, ms: Math.round(performance.now() - startedAt) };
}

// DAT-01: one click saves the dataset as a project from any phase, and a later
// change (here, undoing the plan) is saved on its own.
async function readSaveCheck(page, result) {
  const status = page.locator(".dataset-save [role='status']");
  const before = (await status.innerText()).trim();
  await page.getByRole("button", { name: "Guardar proyecto" }).click();
  await status.filter({ hasText: /Los cambios se guardan solos|Guardado a las/ })
    .waitFor({ state: "visible", timeout: analysisTimeoutMs });
  const afterSave = (await status.innerText()).trim();
  await result.getByRole("button", { name: "Deshacer" }).click();
  const autoSaved = await status.filter({ hasText: /^Guardado a las / })
    .waitFor({ state: "visible", timeout: analysisTimeoutMs }).then(() => true, () => false);
  return { before, afterSave, autoSavedAfterUndo: autoSaved, final: (await status.innerText()).trim() };
}

// RV19: in Entregar, choosing Excel says beforehand whether the dataset fits.
async function readExcelCheck(page) {
  // EX01: Gráficos is optional and lives in «Más»; its panel must load.
  await openFromMore(page, "Gráficos");
  await page.locator(".explore__kpi").first().waitFor({ state: "visible", timeout: analysisTimeoutMs });
  await capturePhase(page, "5-graficos");
  // «Personalizar»: dropping a chart recomputes the panel, and the automatic
  // choice comes back with one click.
  await page.getByRole("button", { name: "Personalizar" }).click();
  const chosen = page.locator(".explore__choices input:checked");
  const chartCount = await chosen.count();
  if (chartCount > 1) {
    await chosen.first().click();
    await page.getByText("Tú elegiste estos gráficos").waitFor({ state: "visible", timeout: probeTimeoutMs });
    await page.waitForFunction(
      (expected) => document.querySelectorAll(".explore__bars").length === expected,
      chartCount - 1,
      { timeout: analysisTimeoutMs },
    );
    await capturePhase(page, "5-graficos-personalizado");
    await page.getByRole("button", { name: "Volver a lo automático" }).click();
    await page.getByText("Columnia eligió estos gráficos").waitFor({ state: "visible", timeout: probeTimeoutMs });
  }
  await page.getByRole("button", { name: "Volver a Limpiar" }).click();
  await page.getByRole("button", { name: "Continuar a Entregar" }).click();
  const format = page.getByRole("combobox", { name: "Formato de exportación" });
  await format.waitFor({ state: "visible", timeout: probeTimeoutMs });
  await capturePhase(page, "6-entregar");
  // UX-01: Entregar starts validating with the checks the data already meets.
  await page.locator(".delivery-quality > summary").click();
  const validatesByDefault = await page.getByRole("radio", { name: /Validar calidad/ }).isChecked();
  await format.selectOption("excel");
  const notice = page.getByRole("alert").filter({ hasText: "Este dataset no cabe en Excel." });
  const blocked = await notice.waitFor({ state: "visible", timeout: 5_000 }).then(() => true, () => false);
  const issues = blocked ? await notice.locator("li").allInnerTexts() : [];
  const exportDisabled = await page.getByRole("button", { name: /[Ee]xportar Excel$/ }).isDisabled();
  await format.selectOption("csv");
  // The prepared dataset exports to Parquet from its history snapshot; free
  // text used to exceed DuckDB's memory limit there.
  // SEG-12: inside the temporary directory that `run` removes.
  const parquetPath = join(temporaryDirectory, "columnia-prepare-flow.parquet");
  const parquet = await invokeWithNativeDialog(
    page,
    "export_dataset",
    { format: "parquet", qualityRules: [], allowUnvalidated: true, privacyMode: "none", onProgress: null },
    "save",
    parquetPath,
  );
  if (!parquet || !existsSync(parquetPath) || statSync(parquetPath).size !== parquet.fileSizeBytes) {
    throw new Error("prepared_parquet_export_invalid");
  }
  return { validatesByDefault, blocked, issues, exportDisabled, parquetBytes: parquet.fileSizeBytes };
}

// «Diseñar el informe»: the four variants over the cleaned dataset, then the
// export and the project, which opens in Power BI Desktop. Only on request.
async function readReportCheck(page, directory) {
  // From Gráficos, over the cleaned data: the report starts with what it shows.
  await openFromMore(page, "Gráficos");
  await page.locator(".explore__kpi").first().waitFor({ state: "visible", timeout: analysisTimeoutMs });
  await capturePhase(page, "5-graficos-limpios");
  const metric = page.getByRole("group", { name: "Qué medir" });
  const shownMetric = (await metric.locator("button[aria-pressed='true']").innerText()).trim();
  await metric.getByRole("button", { name: "Número de filas" }).click();
  await page.locator(".explore[aria-busy='false'] .explore__kpis").waitFor({ timeout: analysisTimeoutMs });
  await capturePhase(page, "5-graficos-filas");
  await metric.getByRole("button", { name: shownMetric }).click();
  await page.locator(".explore[aria-busy='false'] .explore__kpi--main").waitFor({ timeout: analysisTimeoutMs });
  const figures = (await page.locator(".explore__kpi").allInnerTexts()).map((text) => text.replace(/\s+/g, " ").trim());
  await page.getByRole("button", { name: "Crear informe de Power BI" }).click();
  const designer = page.getByRole("dialog", { name: "Diseñar el informe" });
  const stage = designer.getByRole("region", { name: "Vista previa" });
  const variants = {};
  const choose = async (variant) => {
    await designer.getByRole("radio", { name: new RegExp(`^${variant}`) }).check();
    await stage.and(page.locator("[aria-busy='false']")).waitFor({ state: "visible", timeout: analysisTimeoutMs });
  };
  for (const variant of ["Evolución en el tiempo", "Comparar categorías", "Tabla de detalle", "Resumen"]) {
    const startedAt = performance.now();
    await choose(variant);
    const ms = Math.round(performance.now() - startedAt);
    const visuals = await stage.locator("figure:not(.report-visual--table)").allInnerTexts();
    variants[variant] = { ms, visuals: visuals.map((text) => text.replace(/\s+/g, " ").trim().slice(0, 300)) };
    await capturePhase(page, `7-informe-${variant.toLowerCase().replace(/\W+/g, "-")}`);
  }
  await choose(process.env.COLUMNIA_PROBE_REPORT_VARIANT ?? "Resumen");
  await designer.getByRole("button", { name: "Usar este diseño" }).click();
  const unprotected = page.getByRole("checkbox", { name: /^Confirmo que exporto estas columnas sin enmascarar/ });
  if (await unprotected.isVisible()) await unprotected.check();
  await capturePhase(page, "8-entregar-informe");
  const driver = requestNativeDialog("save", join(directory, "ventas-limpias.parquet"));
  await page.getByRole("button", { name: /crear el informe$/ }).click();
  await driver;
  const notice = page.getByRole("status").filter({ hasText: "Informe creado" });
  await notice.waitFor({ state: "visible", timeout: analysisTimeoutMs });
  await capturePhase(page, "9-informe-creado");
  return { shownMetric, figures, variants, notice: (await notice.innerText()).replace(/\s+/g, " ").trim() };
}

async function openFromMore(page, name) {
  await page.locator(".more-menu > summary").click({ timeout: probeTimeoutMs });
  await page.locator(".more-menu").getByRole("button", { name, exact: true }).click({ timeout: probeTimeoutMs });
}

// Everything outside the three steps stays reachable: open each entry of
// «Más», wait for its content and leave Limpiar as it was.
async function openEveryMoreEntry(page) {
  const opened = [];
  const visible = (locator) => locator.waitFor({ state: "visible", timeout: probeTimeoutMs });
  await openFromMore(page, "Datos y análisis");
  await visible(page.locator('.table-region[aria-label="Vista previa del dataset"]'));
  // A small file has one page and nothing to turn.
  const next = page.getByRole("button", { name: "Siguiente" });
  if (await next.isVisible() && await next.isEnabled()) {
    await next.click();
    await visible(page.getByText(/^Filas 51/));
  }
  await capturePhase(page, "7-datos-vista-previa");
  await page.getByRole("tab", { name: "Diagnóstico" }).click();
  await visible(page.getByRole("region", { name: "Perfil de calidad por columna" }));
  await capturePhase(page, "7-datos-diagnostico");
  opened.push("Datos y análisis");
  await page.getByRole("button", { name: "Volver a Limpiar" }).click();
  for (const tool of ["Corregir columna por columna", "Limpiar texto y filas", "Transformar columnas", "Combinar con otro archivo", "Medir el efecto de los cambios"]) {
    await openFromMore(page, tool);
    await visible(page.getByRole("button", { name: `Cerrar «${tool}»` }));
    opened.push(tool);
  }
  await openFromMore(page, "Historial");
  await visible(page.getByRole("complementary", { name: "Historial de cambios" }));
  opened.push("Historial");
  await openFromMore(page, "Consulta SQL");
  const query = page.getByRole("dialog", { name: "Consulta SQL" });
  await query.getByRole("button", { name: "Ejecutar consulta" }).click({ timeout: probeTimeoutMs });
  await visible(query.getByRole("region", { name: "Resultado de consulta SQL" }));
  await capturePhase(page, "7-sql");
  await query.getByRole("button", { name: "Cerrar", exact: true }).click();
  opened.push("Consulta SQL");
  return opened;
}

// COLUMNIA_PROBE_SCREENSHOT_DIR: optional folder for one screenshot per phase,
// used to review the real screens; nothing is captured when it is unset.
async function capturePhase(page, name) {
  const directory = process.env.COLUMNIA_PROBE_SCREENSHOT_DIR;
  if (!directory) return;
  await page.screenshot({ path: join(directory, `${name}.png`), fullPage: true }).catch(() => {});
}

async function runPrepareFlowSteps(page) {
  const startedAt = performance.now();
  await capturePhase(page, "0-cargar");
  await selectDatasetFromApp(page, sourcePath);
  const dialog = importDialogFor(page, sourcePath);
  // A file without doubts opens on its own; the dialog only asks when there are.
  const cleaning = page.getByRole("heading", { name: "Limpia tus datos" });
  await dialog.or(cleaning).first().waitFor({ state: "visible", timeout: analysisTimeoutMs });
  const askedBeforeLoading = !(await cleaning.isVisible());
  if (askedBeforeLoading) await capturePhase(page, "1-importar");
  const reviewSchema = dialog.getByRole("button", { name: "Revisar esquema" });
  const load = dialog.getByRole("button", { name: "Cargar archivo" });
  // A Windows-1252 file (Excel on Windows) is read through a UTF-8 copy
  // after one approval, like a person would give it; the copy gets its own
  // schema review. Click whichever step the dialog enables next.
  const convert = dialog.getByRole("button", { name: "Convertir y continuar" });
  const ready = async (locator) => (await locator.isVisible().catch(() => false))
    && (await locator.isEnabled({ timeout: 100 }).catch(() => false));
  const importDeadline = performance.now() + analysisTimeoutMs;
  let convertedEncoding = false;
  if (askedBeforeLoading) {
    for (;;) {
      if (performance.now() > importDeadline) throw new Error("import_dialog_stuck");
      if (await ready(load)) {
        await load.click();
        break;
      }
      if (!convertedEncoding && await ready(convert)) {
        await convert.click();
        convertedEncoding = true;
      } else if (await ready(reviewSchema)) {
        await reviewSchema.click();
      }
      await sleep(250);
    }
  }
  await cleaning.waitFor({ state: "visible", timeout: analysisTimeoutMs });
  // The quality analysis of a large file can take minutes in a debug build.
  const apply = page.getByRole("button", { name: /^Aplicar \d+ cambios?$/ });
  await apply.waitFor({ state: "visible", timeout: analysisTimeoutMs });
  const loadAndAnalyzeMs = performance.now() - startedAt;
  await capturePhase(page, "2-limpiar");
  const moreEntries = await openEveryMoreEntry(page);
  const proposal = await page.locator(".prepare-proposal__item label").allInnerTexts();
  const fillPreview = await readFillPreview(page);
  const variants = await readVariants(page);
  const textNumbers = await readTextNumbers(page);
  const cleanedPreview = await readCleanedPreview(page);
  const applyLabel = (await apply.textContent())?.trim() ?? "";
  const typesBefore = await columnTypes(page);

  // Sample the synchronous get_app_info round trip while the plan runs.
  const samples = [];
  let sampling = true;
  const sampler = (async () => {
    // `sampling` is set to false after the plan finishes, outside this loop.
    // oxlint-disable-next-line no-unmodified-loop-condition
    while (sampling) {
      const sampleStartedAt = performance.now();
      await invoke(page, "get_app_info");
      samples.push(performance.now() - sampleStartedAt);
      await sleep(50);
    }
  })();
  const applyStartedAt = performance.now();
  await apply.click();
  const result = page.getByRole("region", { name: "Listo: cambios aplicados" });
  await result.waitFor({ state: "visible", timeout: analysisTimeoutMs });
  const applyMs = performance.now() - applyStartedAt;
  sampling = false;
  await sampler;
  await result.getByText("Calculando las cifras de antes y después…").waitFor({ state: "detached", timeout: analysisTimeoutMs });
  await capturePhase(page, "4-resultado");
  if (cleanedPreview && !(await previewedRowsAreApplied(page, cleanedPreview))) throw new Error("cleaned_preview_differs_from_applied");
  const resultText = (await result.innerText()).replace(/\s+/g, " ").trim();
  // RV18: which columns reach the delivery as numbers. Names and engine types only.
  const typed = await columnTypes(page)
    .then((types) => Object.entries(types).map(([name, type]) => `${name}:${type}`), (error) => [`error:${String(error)}`]);
  const announcedChecks = await announcedVersusApplied(page, { proposal, fillPreview, typesBefore, resultText });
  if (variants) {
    checksOfVariants(announcedChecks, variants, await cellsWith(page, variants.rows));
  }
  if (textNumbers) {
    const typesNow = await columnTypes(page);
    announcedChecks.push({
      change: "text-numbers",
      announced: textNumbers.columns.length,
      applied: textNumbers.columns.filter((name) => /^(i|u|f)\d+$/.test(typesNow[name] ?? "")).length,
    });
    const nulls = resultText.match(/([\d.,]+) textos? entre números/);
    announcedChecks.push({ change: "text-numbers-nulls", announced: textNumbers.texts, applied: nulls ? countIn(nulls[1]) : 0 });
    const typesCheck = announcedChecks.find(({ change }) => change === "types");
    if (typesCheck) typesCheck.announced += textNumbers.columns.length;
  }
  const mismatches = announcedChecks.filter((check) => check.announced !== check.applied);
  const reportDirectory = process.env.COLUMNIA_PROBE_REPORT_DIR;
  if (reportDirectory) {
    const reportCheck = await readReportCheck(page, reportDirectory);
    return { status: mismatches.length === 0 ? "passed" : "failed", phase: "native_report_flow", columnTypesAfterApply: typed, announcedChecks, reportCheck };
  }
  const databaseDelivery = await readDatabaseDelivery(page);
  const saveCheck = await readSaveCheck(page, result);
  // «Deshacer» ran just before: every spelling must be back.
  if (variants && (await cellsWith(page, variants.rows)) !== variants.cellsBefore) throw new Error("variants_not_restored_by_undo");
  const excelCheck = await readExcelCheck(page);
  const sorted = [...samples].sort((left, right) => left - right);
  const round = (value) => Number(value.toFixed(1));
  return {
    status: mismatches.length === 0 ? "passed" : "failed",
    ...(mismatches.length === 0 ? {} : { errorCode: "announced_differs_from_applied" }),
    phase: "native_prepare_flow",
    fileName: sourceFileName,
    sizeBytes: statSync(sourcePath).size,
    askedBeforeLoading,
    moreEntries,
    convertedEncoding,
    loadAndAnalyzeMs: round(loadAndAnalyzeMs),
    proposal,
    fillPreview,
    applyLabel,
    columnTypesAfterApply: typed,
    announcedChecks,
    databaseDelivery,
    saveCheck,
    excelCheck,
    applyMs: round(applyMs),
    appInfoSamples: samples.length,
    appInfoMedianMs: sorted.length ? round(sorted[Math.floor(sorted.length / 2)]) : null,
    appInfoMaxMs: sorted.length ? round(sorted[sorted.length - 1]) : null,
    resultSummary: resultText,
    forbiddenPathFields: false,
  };
}

async function run() {
  temporaryDirectory = mkdtempSync(join(tmpdir(), "columnia-native-selectors-"));
  const recipePath = join(temporaryDirectory, "native-selector-probe.json");
  const exportPath = join(temporaryDirectory, "native-selector-probe.csv");
  browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 5_000 });
  const page = await findPage();
  if (prepareFlow) {
    if (!requestedDatasetPath) throw new Error("prepare_flow_requires_dataset_path");
    return runPrepareFlow(page);
  }

  // First, before any file dialog: the file driver's Enter fallback must not
  // be what answers this confirmation.
  const remoteConfirmationFlow = requestedDatasetPath ? null : await runRemoteConfirmationFlow(page);

  const source = await invokeWithNativeDialog(page, "pick_dataset_source", {}, "open", sourcePath);
  if (!validSource(source)) throw new Error("dataset_picker_invalid");

  if (requestedDatasetPath) {
    if (extname(sourcePath).toLowerCase() !== ".csv") throw new Error("large_dataset_format_invalid");
    const benchmark = await runLargeDatasetBenchmark(page, source);
    return {
      status: "passed",
      phase: "native_large_dataset",
      dialogs: ["open_dataset"],
      sourcePickerVerified: true,
      outputsVerified: true,
      forbiddenPathFields: false,
      datasetBenchmark: benchmark,
    };
  }

  await invoke(page, "discard_dataset_selection", { selectionId: source.selectionId });

  const emptyRecipe = {
    renames: [],
    casts: [],
    dateParses: [],
    filters: [],
    calculatedColumn: null,
    findReplace: null,
    keepColumns: null,
    splitColumn: null,
    mergeColumns: null,
    outlierTreatments: [],
    groupSummary: null,
    contactNormalizations: [],
    textExtractions: [],
  };
  const savedRecipe = await invokeWithNativeDialog(
    page,
    "save_transform_recipe",
    {
      recipe: emptyRecipe,
      name: "Native selector probe",
      sourceSchema: [
        { name: "id", dataType: "Int64" },
        { name: "value", dataType: "String" },
      ],
    },
    "save",
    recipePath,
  );
  if (!validRecipe(savedRecipe) || !existsSync(recipePath)) throw new Error("recipe_save_invalid");

  const pickedRecipe = await invokeWithNativeDialog(
    page,
    "pick_transform_recipe",
    {},
    "open",
    recipePath,
  );
  if (!validRecipe(pickedRecipe)) throw new Error("recipe_picker_invalid");

  const seeded = await invoke(page, "probe_seed_dataset");
  if (!seeded || seeded.fileName !== "native-probe.csv" || forbiddenFields(seeded).length > 0) {
    throw new Error("dataset_seed_invalid");
  }
  const exported = await invokeWithNativeDialog(
    page,
    "export_dataset",
    { format: "csv", qualityRules: [], allowUnvalidated: true, privacyMode: "none", onProgress: null },
    "save",
    exportPath,
  );
  if (
    !exported
    || exported.format !== "CSV"
    || typeof exported.fileName !== "string"
    || !exported.fileName.endsWith(".csv")
    || !Number.isInteger(exported.fileSizeBytes)
    || exported.fileSizeBytes <= 0
    || !existsSync(exportPath)
    || statSync(exportPath).size <= 0
    || forbiddenFields(exported).length > 0
  ) {
    throw new Error("export_selector_invalid");
  }

  const roundTrips = [];
  roundTrips.push(await exportRoundTripFormat(
    page,
    "csv",
    join(temporaryDirectory, "native-round-trip.csv"),
  ));
  roundTrips.push(await exportRoundTripFormat(
    page,
    "excel",
    join(temporaryDirectory, "native-round-trip.xlsx"),
  ));
  roundTrips.push(await exportRoundTripFormat(
    page,
    "parquet",
    join(temporaryDirectory, "native-round-trip.parquet"),
  ));

  const reusableTaskFlow = await runReusableTaskFlow(page, emptyRecipe);

  return {
    status: "passed",
    phase: "native_file_selectors",
    dialogs: ["open_dataset", "save_recipe", "open_recipe", "save_export"],
    sourcePickerVerified: true,
    recipeSaveVerified: true,
    recipePickerVerified: true,
    exportPickerVerified: true,
    outputsVerified: true,
    realImportRoundTrips: roundTrips,
    reusableTaskFlow,
    remoteConfirmationFlow,
    csvBytesLoaded: true,
    excelAndParquetBytesLoaded: true,
    forbiddenPathFields: false,
    interactions: [
      "pick_dataset_source",
      "discard_dataset_selection",
      "save_transform_recipe",
      "pick_transform_recipe",
      "probe_seed_dataset",
      "export_dataset:csv",
      "pick_dataset_source:csv",
      "load_dataset_selection:csv",
      "export_dataset:excel",
      "pick_dataset_source:excel",
      "inspect_workbook_sheets:excel",
      "load_dataset_selection:excel",
      "export_dataset:parquet",
      "pick_dataset_source:parquet",
      "load_dataset_selection:parquet",
      "save_reusable_task",
      "reusable_task_schema_mismatch_requires_confirmation",
      "reusable_task_compatible_import_auto_applies",
      "delete_reusable_task",
      "test_database_connection:native_cancel",
      "test_database_connection:native_confirm",
    ],
  };
}

try {
  const result = await run();
  console.log(JSON.stringify(result));
  // QA-54: a caller that only reads the exit code must not take a failed
  // result (such as announced_differs_from_applied) as a pass.
  process.exitCode = result?.status === "passed" ? 0 : 1;
} catch (error) {
  console.log(JSON.stringify({
    status: "failed",
    phase: "native_file_selectors_failed",
    errorCode: error instanceof Error ? error.message : "native_selectors_failed",
    diagnostics: error instanceof Error && Array.isArray(error.diagnostics) ? error.diagnostics : [],
    interactions: [],
  }));
  process.exitCode = 1;
} finally {
  if (browser) await browser.close().catch(() => {});
  if (temporaryDirectory) rmSync(temporaryDirectory, { recursive: true, force: true });
}
