import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import type { DatasetPreview, DatasetSourceInspection, ImportProfile } from "../../bridge";
import {
  LEGACY_ENCODING_PREFIX,
  beginDatasetLoad,
  beginDelimitedHeaderReview,
  beginSchemaPreview,
  completeSchemaPreview,
  failSchemaPreview,
  legacyEncodingExample,
  recoverDatasetLoadCancellationFailure,
  schemaMismatchInspection,
  completeDelimitedHeaderReview,
  createReadyDatasetStatus,
  dateLikeTextColumns,
  delimitedHeaderInspection,
  directLoadDecision,
  directLoadInspection,
  needsResourcePreflight,
  requestDatasetLoadCancellation,
  restoreDatasetAfterLoadFailure,
  setLoadInspectionError,
  updateDatasetLoadProgress,
  updateSheetSelection,
  workbookInspection,
} from "./loadModel";

const dataset: DatasetPreview = {
  fileName: "anterior.csv",
  fileSizeBytes: 10,
  rowCount: 1,
  columnCount: 1,
  columns: [{ name: "id", dataType: "String" }],
  rows: [["1"]],
};

const workbook: DatasetSourceInspection = {
  selectionId: "opaque-selection",
  fileName: "libro.xlsx",
  fileSizeBytes: 2048,
  format: "excel",
  isCompressedContainer: true,
  defaultSheetId: "sheet-2",
  sheets: [
    { id: "sheet-1", name: "Enero", hidden: false, mergedCellCount: 0 },
    { id: "sheet-2", name: "Febrero", hidden: false, mergedCellCount: 0 },
  ],
  resourceEstimate: {
    processingPath: "inMemory",
    estimatedMaterializationRamBytes: 256 * 1024 * 1024 + 8192,
    estimatedTemporaryDiskBytes: 2048,
  },
};

describe("loadModel", () => {
  it("mantiene la carga pendiente hasta revisar ambas interpretaciones de encabezado", () => {
    const source: DatasetSourceInspection = {
      ...workbook,
      fileName: "ventas.csv",
      format: "csv",
      fileSizeBytes: 128,
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
    };
    const pending = delimitedHeaderInspection(source);
    expect(pending).toMatchObject({
      kind: "sheet",
      selectedSheetId: "",
      headerMode: "firstRow",
      headerReviewLoading: true,
      headerReview: null,
    });
    if (pending.kind !== "sheet") throw new Error("Se esperaba una revisión delimitada.");

    const ready = completeDelimitedHeaderReview(pending, {
      delimiter: ";",
      firstRow: {
        headerMode: "firstRow",
        columns: [{ name: "id", dataType: "String" }],
        rows: [["1"]],
        includesFirstRow: false,
        sampleTruncated: false,
      },
      generated: {
        headerMode: "generated",
        columns: [{ name: "column_1", dataType: "String" }],
        rows: [["id"], ["1"]],
        includesFirstRow: true,
        sampleTruncated: false,
      },
    });
    const selected = updateSheetSelection(ready, {
      kind: "header_mode_changed",
      headerMode: "generated",
    });
    expect(selected).toMatchObject({
      kind: "sheet",
      headerMode: "generated",
      headerReviewLoading: false,
      headerReview: { delimiter: ";", generated: { includesFirstRow: true } },
    });
  });

  it("retiene y restaura el dataset activo si falla o se cancela un reemplazo", () => {
    const previous = createReadyDatasetStatus(dataset);
    const loading = beginDatasetLoad(previous);

    expect(loading).toMatchObject({ kind: "loading", previous });
    expect(restoreDatasetAfterLoadFailure(loading)).toBe(previous);
    expect(restoreDatasetAfterLoadFailure(beginDatasetLoad({ kind: "empty" }))).toEqual({ kind: "empty" });
  });

  it("actualiza progreso y solicitud de cancelación solo durante una carga", () => {
    const loading = beginDatasetLoad({ kind: "empty" });
    const progressed = updateDatasetLoadProgress(loading, {
      operation: "load",
      stage: "Leyendo filas",
      percent: 40,
    });

    expect(progressed).toMatchObject({
      kind: "loading",
      progress: { stage: "Leyendo filas", percent: 40 },
    });
    expect(requestDatasetLoadCancellation(progressed)).toMatchObject({
      kind: "loading",
      cancelRequested: true,
    });
    expect(requestDatasetLoadCancellation({ kind: "empty" })).toEqual({ kind: "empty" });
  });

  it("modela selección de hoja, encabezados y error sin perder el libro inspeccionado", () => {
    const selected = workbookInspection(workbook);
    expect(selected).toMatchObject({
      kind: "sheet",
      selectedSheetId: "sheet-2",
      headerMode: "firstRow",
    });

    const changed = updateSheetSelection(selected, {
      kind: "header_mode_changed",
      headerMode: "generated",
    });
    const failed = setLoadInspectionError(changed, "No se pudo leer la hoja");
    expect(failed).toMatchObject({
      kind: "sheet",
      source: workbook,
      headerMode: "generated",
      error: "No se pudo leer la hoja",
    });
  });

  it("pide revisar recursos antes de un archivo grande o una ruta source-backed", () => {
    expect(needsResourcePreflight(workbook)).toBe(true);
    expect(needsResourcePreflight({
      ...workbook,
      fileSizeBytes: 12,
      isCompressedContainer: false,
      resourceEstimate: { ...workbook.resourceEstimate, processingPath: "inMemory" },
    })).toBe(false);
    expect(needsResourcePreflight({
      ...workbook,
      fileSizeBytes: 12,
      isCompressedContainer: false,
      resourceEstimate: { ...workbook.resourceEstimate, processingPath: "sourceBacked" },
    })).toBe(true);
  });

  it("reutiliza solo la hoja exacta y el modo de encabezados guardado", () => {
    const profile: ImportProfile = {
      version: 1,
      format: "excel",
      sheetName: "Enero",
      headerMode: "generated",
      schema: [{ name: "column_1", dataType: "String" }],
    };
    const selected = workbookInspection(workbook, profile);
    expect(selected).toMatchObject({
      kind: "sheet",
      selectedSheetId: "sheet-1",
      headerMode: "generated",
      useSavedProfile: true,
      profileCanBeApplied: true,
    });

    const changed = updateSheetSelection(selected, { kind: "sheet_changed", sheetId: "sheet-2" });
    expect(changed).toMatchObject({ kind: "sheet", selectedSheetId: "sheet-2", useSavedProfile: false });
    const reused = updateSheetSelection(changed, { kind: "profile_toggled", useProfile: true });
    expect(reused).toMatchObject({ kind: "sheet", selectedSheetId: "sheet-1", headerMode: "generated", useSavedProfile: true });
  });

  it("no aplica convenciones guardadas a CSV source-backed", () => {
    const source: DatasetSourceInspection = {
      ...workbook,
      fileName: "ventas.csv",
      format: "csv",
      sheets: [],
      defaultSheetId: null,
      isCompressedContainer: false,
      resourceEstimate: { ...workbook.resourceEstimate, processingPath: "sourceBacked" },
    };
    const profile: ImportProfile = {
      version: 1,
      format: "csv",
      headerMode: "firstRow",
      dateConvention: "dmy",
      numberConvention: "commaDecimalDotGrouping",
      schema: [
        { name: "fecha", dataType: "Date" },
        { name: "importe", dataType: "Float64" },
      ],
    };

    expect(delimitedHeaderInspection(source, profile)).toMatchObject({
      kind: "sheet",
      dateConvention: "unresolved",
      numberConvention: "unresolved",
      useSavedProfile: true,
    });

    const inMemorySource = {
      ...source,
      resourceEstimate: { ...source.resourceEstimate, processingPath: "inMemory" as const },
    };
    expect(delimitedHeaderInspection(inMemorySource, profile)).toMatchObject({
      kind: "sheet",
      dateConvention: "dmy",
      numberConvention: "commaDecimalDotGrouping",
    });
  });

  it("no sustituye una hoja guardada que ya no existe por la hoja predeterminada", () => {
    const profile: ImportProfile = {
      version: 1,
      format: "excel",
      sheetName: "Marzo",
      headerMode: "generated",
      schema: [{ name: "column_1", dataType: "String" }],
    };
    expect(workbookInspection(workbook, profile)).toMatchObject({
      kind: "sheet",
      selectedSheetId: "sheet-2",
      headerMode: "firstRow",
      profileCanBeApplied: false,
      useSavedProfile: false,
      suggestedProfile: profile,
    });
  });
});

describe("columnas de texto con nombre de fecha", () => {
  it("reconoce nombres de fecha habituales y solo entre las columnas de texto", () => {
    const text = (name: string) => ({ name, dataType: "String" });
    expect(dateLikeTextColumns([
      text("fecha_alta"), text("Fecha de pago"), text("f_vencimiento"), text("created_at"),
      text("updatedAt"), text("OrderDate"), text("día"), text("mes"), text("FH_REGISTRO"),
      { name: "fecha_numero", dataType: "Int64" },
      { name: "date", dataType: "Date" },
    ])).toEqual([
      "fecha_alta", "Fecha de pago", "f_vencimiento", "created_at",
      "updatedAt", "OrderDate", "día", "mes", "FH_REGISTRO",
    ]);
  });

  it("no confunde palabras que solo contienen las letras de una fecha", () => {
    const text = (name: string) => ({ name, dataType: "Utf8" });
    expect(dateLikeTextColumns([
      text("update"), text("mesa"), text("dias_credito"), text("formato"), text("f"), text("at"), text("estado"),
    ])).toEqual([]);
  });
});

describe("modelo de Cargar sin cubrir (QA-38)", () => {
  it("comparte con Rust el prefijo de la codificación heredada", () => {
    const rust = readFileSync(resolve("src-tauri/src/dataset.rs"), "utf8");
    const declared = /const LEGACY_ENCODING_PREFIX: &str = "([^"]+)";/.exec(rust)?.[1];
    expect(declared).toBe(LEGACY_ENCODING_PREFIX);
    expect(legacyEncodingExample(`${LEGACY_ENCODING_PREFIX}Año`)).toBe("Año");
    expect(legacyEncodingExample("otro error")).toBeNull();
    expect(legacyEncodingExample(null)).toBeNull();
  });

  it("abre, completa y falla la vista previa de esquema solo con una hoja elegida", () => {
    const selected = workbookInspection(workbook);
    const loading = beginSchemaPreview(selected);
    expect(loading).toMatchObject({ schemaPreview: null, schemaPreviewLoading: true, schemaPreviewError: null });
    const preview = { rowCount: 1, columns: [], schemaMismatch: null };
    expect(completeSchemaPreview(loading, preview)).toMatchObject({ schemaPreview: preview, schemaPreviewLoading: false });
    expect(failSchemaPreview(loading, "sin acceso")).toMatchObject({ schemaPreview: null, schemaPreviewError: "sin acceso" });
    const idle = { kind: "idle" } as const;
    expect(beginSchemaPreview(idle)).toBe(idle);
    expect(completeSchemaPreview(idle, preview)).toBe(idle);
    expect(failSchemaPreview(idle, "x")).toBe(idle);
  });

  it("solo revisa encabezados de archivos delimitados", () => {
    const workbookSelection = workbookInspection(workbook);
    expect(beginDelimitedHeaderReview(workbookSelection)).toBe(workbookSelection);
    const delimited = workbookInspection({ ...workbook, format: "csv", fileName: "ventas.csv" });
    expect(beginDelimitedHeaderReview(delimited)).toMatchObject({ headerReview: null, headerReviewLoading: true, error: null });
  });

  it("guarda la discrepancia de esquema y el fallo al cancelar una carga", () => {
    const profile = { version: 1, format: "csv", schema: [] } as unknown as ImportProfile;
    const mismatch = { code: "importProfileSchemaMismatch" as const, missingColumns: ["id"], addedColumns: [], changedTypes: [] };
    expect(schemaMismatchInspection(workbook, profile, mismatch, "s1", "firstRow")).toEqual({
      kind: "schema_mismatch", source: workbook, profile, mismatch, sheetId: "s1", headerMode: "firstRow",
    });
    const loading = beginDatasetLoad({ kind: "ready", dataset } as never);
    expect(recoverDatasetLoadCancellationFailure(loading, "no respondió")).toMatchObject({ cancelRequested: false, cancellationError: "no respondió" });
    const idle = { kind: "idle" } as never;
    expect(recoverDatasetLoadCancellationFailure(idle, "x")).toBe(idle);
  });
});

describe("decisión de carga directa", () => {
  const source = (overrides: Partial<DatasetSourceInspection> = {}): DatasetSourceInspection => ({
    selectionId: "directa",
    fileName: "ventas.csv",
    fileSizeBytes: 100,
    format: "csv",
    sheets: [],
    defaultSheetId: null,
    isCompressedContainer: false,
    resourceEstimate: { processingPath: "inMemory", estimatedMaterializationRamBytes: 1, estimatedTemporaryDiskBytes: 1 },
    ...overrides,
  });
  const book = (overrides: Partial<DatasetSourceInspection> = {}) => source({
    format: "excel",
    isCompressedContainer: true,
    sheets: [{ id: "s1", name: "Hoja1", hidden: false, mergedCellCount: 0 }],
    ...overrides,
  });
  const columns = (names: string[]) => names.map((name) => ({ name, dataType: "String" }));
  const review = (names = ["cliente", "total"], rows = [["Ana", "10.5"]], raw: Array<string | null> = names) => ({
    delimiter: ",",
    firstRow: { headerMode: "firstRow" as const, columns: columns(names), rows, includesFirstRow: false, sampleTruncated: false },
    generated: { headerMode: "generated" as const, columns: columns(raw.map((_, i) => `column_${i + 1}`)), rows: [raw as string[], ...rows], includesFirstRow: true, sampleTruncated: false },
  });
  const schema = (names = ["cliente", "total"]) => ({ rowCount: 1, columns: columns(names), schemaMismatch: null });
  const direct = (input: DatasetSourceInspection, patch: object = {}, header: ReturnType<typeof review> | null = review()) => {
    const state = directLoadInspection(workbookInspection(input));
    return directLoadDecision({ ...state, headerReview: header, schemaPreview: schema(), ...patch } as typeof state);
  };

  it("carga sin preguntar un CSV, un Excel de una hoja, un Parquet y un JSON sin dudas", () => {
    expect(direct(source())).toBe("load");
    expect(direct(source({ format: "tsv" }))).toBe("load");
    expect(direct(book(), {}, null)).toBe("load");
    expect(direct(source({ format: "parquet" }), {}, null)).toBe("load");
    expect(direct(source({ format: "json" }), {}, null)).toBe("load");
  });

  it("espera mientras faltan los encabezados o el esquema", () => {
    expect(direct(source(), {}, null)).toBe("wait");
    expect(direct(source(), { headerReviewLoading: true })).toBe("wait");
    expect(direct(source(), { schemaPreview: null })).toBe("wait");
    expect(direct(source(), { schemaPreviewLoading: true })).toBe("wait");
    expect(direct(book(), { schemaPreview: null }, null)).toBe("wait");
    expect(direct(source({ format: "parquet" }), { schemaPreview: null }, null)).toBe("wait");
  });

  it("no decide nada si no es una carga directa", () => {
    expect(directLoadDecision({ kind: "idle" })).toBeNull();
    expect(directLoadDecision(workbookInspection(source()))).toBeNull();
  });

  it.each([
    ["error de lectura", { error: "no se pudo" }],
    ["codificación heredada", { schemaPreviewError: `${LEGACY_ENCODING_PREFIX}x` }],
    ["perfil guardado aplicable", { profileCanBeApplied: true }],
    ["esquema distinto", { schemaPreview: { ...schema(), schemaMismatch: { code: "importProfileSchemaMismatch", missingColumns: ["a"], addedColumns: [], changedTypes: [] } } }],
    ["columnas sin convertir", { schemaPreview: { ...schema(), unconvertedColumns: [{ column: "total", convention: "number", invalidCount: 1, example: "x" }] } }],
    ["filas de título", { schemaPreview: { ...schema(), titleRowCount: 1 } }],
  ])("pregunta por %s", (_, patch) => {
    expect(direct(source(), patch)).toBe("review");
  });

  it("pregunta si el archivo es grande o se lee por bloques", () => {
    const sourceBacked = { processingPath: "sourceBacked" as const, estimatedMaterializationRamBytes: 1, estimatedTemporaryDiskBytes: null };
    for (const make of [source, book]) {
      expect(direct(make({ fileSizeBytes: 64 * 1024 * 1024 }))).toBe("review");
      expect(direct(make({ resourceEstimate: sourceBacked }))).toBe("review");
    }
    expect(direct(source({ isCompressedContainer: true }))).toBe("review");
  });

  it("pregunta si el libro tiene varias hojas, alguna oculta o ninguna", () => {
    const sheet = { id: "s1", name: "Hoja1", hidden: false, mergedCellCount: 0 };
    expect(direct(book({ sheets: [sheet, { ...sheet, id: "s2" }] }))).toBe("review");
    expect(direct(book({ sheets: [{ ...sheet, hidden: true }] }))).toBe("review");
    expect(direct(book({ sheets: [] }))).toBe("review");
  });

  it.each([
    ["una sola columna", review(["cliente;total"], [["Ana;10"]])],
    ["ninguna fila de datos", review(["cliente", "total"], [])],
    ["encabezado vacío", review(["cliente", "column_2"], [["Ana", "1"]], ["cliente", null])],
    ["nombre repetido por el motor", review(["total", "total_duplicated_0"], [["1", "2"]], ["total", "total"])],
    ["número como encabezado", review(["cliente", "2024"])],
    ["fecha como encabezado", review(["cliente", "31/12/2024"])],
    ["nombre generado", review(["cliente", "column_2"])],
    ["fila de título", review(["Informe anual", "column_2", "column_3"], [["a", "b", "c"]], ["Informe anual", null, null])],
    ["carácter de sustituci\u00f3n en un nombre", review(["cliente", "ciudad\uFFFD"])],
    ["mojibake en un encabezado", review(["cliente", "poblaciÃ³n"], [["Ana", "Bogotá"]])],
    ["un carácter perdido en una celda", review(["cliente", "ciudad"], [["Ana", "Bogot\uFFFD"]])],
    ["una coma que puede ser de miles o decimal", review(["cliente", "total"], [["Ana", "1,234"], ["Eva", "12,500"], ["Luis", "7"]])],
  ])("pregunta por %s", (_, header) => {
    expect(direct(source(), {}, header)).toBe("review");
  });

  it("no pregunta por los números que Limpiar ya sabe leer", () => {
    for (const totals of [["1.234,56", "12,5"], ["1,234", "8,75"], ["1,234", "1,234.50"], ["RD$ 1,234", "RD$ 950"], ["0,125", "0,250"]]) {
      expect(direct(source(), {}, review(["cliente", "total"], totals.map((total) => ["Ana", total]))), totals.join()).toBe("load");
    }
  });

  it("no confunde una coma decimal aislada ni un nombre con número final", () => {
    expect(direct(source(), {}, review(["cliente", "nota"], [["Ana", "1,5"], ["Eva", "sin nota"], ["Luis", "otra"]]))).toBe("load");
    expect(direct(source(), {}, review(["ventas_1", "ventas_2"], [["a", "b"]]))).toBe("load");
    // Limpiar repairs it.
    expect(direct(source(), {}, review(["cliente", "ciudad"], [["Ana", "BogotÃ¡"]]))).toBe("load");
  });

  it.each([
    ["sin filas", { ...schema(), rowCount: 0 }],
    ["sin columnas", schema([])],
    ["encabezado repetido", schema(["total", "total_2"])],
    ["número como encabezado", schema(["cliente", "10,5"])],
    ["nombre generado", schema(["cliente", "column_2"])],
  ])("pregunta por un Excel %s", (_, preview) => {
    expect(direct(book(), { schemaPreview: preview }, null)).toBe("review");
  });
});
