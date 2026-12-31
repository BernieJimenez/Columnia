import { describe, expect, it } from "vitest";
// Fixtures use the type names the engine really sends ("str", "i64").

import type { ColumnProfile, DatasetPreview, DatasetProfile } from "../../bridge";
import {
  applyLabel,
  buildPrepareProposal,
  looksLikeIdentifier,
  dateExample,
  dateExamples,
  defaultProposalSelection,
  firstChanges,
  imputationExamples,
  proposalImputeCells,
  proposalImputeFigures,
  proposalItemTitle,
  proposalOptions,
  savedProposalSelection,
  selectedProposalCount,
  uncheckedProposalNote,
} from "./proposalModel";

const column = (overrides: Partial<ColumnProfile>) =>
  ({
    nullCount: 0,
    uniqueCount: 4,
    sentinelCount: 0,
    median: null,
    dataType: "str",
    averageLength: 8,
    suggestedType: null,
    privacySignal: null,
    ...overrides,
  }) as ColumnProfile;

const dataset: DatasetPreview = {
  fileName: "clientes.csv",
  fileSizeBytes: 100,
  rowCount: 100,
  columnCount: 3,
  columns: [
    { name: "ciudad", dataType: "str" },
    { name: "monto", dataType: "i64" },
    { name: "_cambios", dataType: "str" },
  ],
  rows: [
    [" Santiago ", "10", "x"],
    ["Santiago", null, " y "],
    [null, "30", null],
    ["La Vega", "40", null],
  ],
};

const profile = (overrides: Partial<DatasetProfile> = {}): DatasetProfile =>
  ({
    rowCount: 100,
    duplicateRowCount: 0,
    columns: [
      column({ name: "ciudad", nullCount: 1, uniqueCount: 2 }),
      column({ name: "monto", dataType: "i64", nullCount: 1, uniqueCount: 3, median: 30 }),
      column({ name: "_cambios", nullCount: 2, uniqueCount: 2, sentinelCount: 5 }),
    ],
    ...overrides,
  }) as DatasetProfile;

describe("buildPrepareProposal", () => {
  it("proposes trimming with real examples and imputation per column", () => {
    const items = buildPrepareProposal(profile(), dataset);
    expect(items.map((item) => item.id)).toEqual(["trim", "impute"]);
    expect(items[0].examples).toEqual([{ column: "ciudad", before: " Santiago ", after: "Santiago" }]);
    expect(items[1].title).toBe("Rellenar 2 nulos en 2 columnas");
    expect(items[1].examples.map((example) => example.after)).toEqual([
      "valor más frecuente · 1 celda",
      "mediana (30) · 1 celda",
    ]);
  });

  it("adds sentinels and duplicates and skips text columns without a repeated value", () => {
    const items = buildPrepareProposal(
      profile({
        duplicateRowCount: 1,
        columns: [
          column({ name: "ciudad", nullCount: 1, uniqueCount: 99, sentinelCount: 2 }),
          column({ name: "monto", dataType: "i64", nullCount: 4, median: null }),
        ],
      }),
      dataset,
    );
    expect(items.map((item) => item.id)).toEqual(["sentinels", "trim", "duplicates"]);
    expect(items[0].title).toBe("Convertir 2 marcadores «sin dato» en 1 columna");
    expect(items[2].title).toBe("Quitar 1 fila duplicada");
  });

  it("never fills identifiers, names, dates, free text or columns with many gaps (RV17)", () => {
    const items = buildPrepareProposal(
      profile({
        columns: [
          column({ name: "CustomerID", nullCount: 3, uniqueCount: 40 }),
          column({ name: "InvoiceNo", nullCount: 2, uniqueCount: 10 }),
          column({ name: "vm_id", dataType: "i64", nullCount: 2, uniqueCount: 50, median: 7 }),
          // QA-33: Spanish identifier names too.
          column({ name: "id_cliente", nullCount: 2, uniqueCount: 5 }),
          column({ name: "codigo_postal", nullCount: 2, uniqueCount: 5 }),
          column({ name: "num_factura", dataType: "i64", nullCount: 2, uniqueCount: 50, median: 7 }),
          column({ name: "cliente", nullCount: 2, uniqueCount: 5, privacySignal: "name" }),
          column({ name: "alta", nullCount: 2, uniqueCount: 5, suggestedType: "date" }),
          column({ name: "comentario", nullCount: 2, uniqueCount: 60 }),
          column({ name: "nota", nullCount: 2, uniqueCount: 3, averageLength: 120 }),
          column({ name: "segmento", nullCount: 30, uniqueCount: 3 }),
          column({ name: "categoria", nullCount: 3, uniqueCount: 3, sentinelCount: 2 }),
          column({ name: "monto", dataType: "i64", nullCount: 2, uniqueCount: 80, median: 30 }),
        ],
      }),
      dataset,
    );
    const impute = items.find((item) => item.id === "impute");
    expect(impute?.columns?.map((entry) => entry.name)).toEqual(["categoria", "monto"]);
  });

  it("announces exactly the cells it will fill, following the selection (FUN-06)", () => {
    const items = buildPrepareProposal(
      profile({
        columns: [
          column({ name: "categoria", nullCount: 3, uniqueCount: 3, sentinelCount: 2 }),
          column({ name: "monto", dataType: "i64", nullCount: 2, uniqueCount: 80, median: 30 }),
        ],
      }),
      dataset,
    );
    const impute = items.find((item) => item.id === "impute")!;
    const selection = { ...defaultProposalSelection(items), impute: true };
    expect(proposalItemTitle(impute, selection)).toBe("Rellenar 7 nulos en 2 columnas");
    expect(proposalItemTitle(impute, { ...selection, sentinels: false })).toBe(
      "Rellenar 5 nulos en 2 columnas",
    );
  });

  it("gives Revisar the figures of «Rellenar nulos» per column, the same as the item (proposalImputeFigures)", () => {
    const filled = profile({
      columns: [
        column({ name: "CustomerID", nullCount: 3, uniqueCount: 40 }),
        column({ name: "categoria", nullCount: 3, uniqueCount: 3, sentinelCount: 2 }),
        column({ name: "monto", dataType: "i64", nullCount: 2, uniqueCount: 80, median: 30 }),
      ],
    });
    const figures = proposalImputeFigures(filled);
    expect(figures).toEqual({
      columns: [
        { column: "categoria", nulls: 3, markers: 2, cells: 5 },
        { column: "monto", nulls: 2, markers: 0, cells: 2 },
      ],
      nulls: 5,
      markers: 2,
      cells: 7,
    });
    const impute = buildPrepareProposal(filled, dataset).find((item) => item.id === "impute")!;
    expect(proposalImputeCells(impute)).toBe(figures.cells);
    expect(impute.title).toBe(`Rellenar ${figures.cells} nulos en ${figures.columns.length} columnas`);
    expect(proposalImputeFigures(profile({ columns: [column({ name: "id", nullCount: 2 })] })).cells).toBe(0);
  });

  it("uses the engine's simulation of the whole chain when there is one (RV17)", () => {
    const items = buildPrepareProposal(
      profile({
        duplicateRowCount: 1,
        columns: [
          column({ name: "categoria", nullCount: 3, uniqueCount: 3, sentinelCount: 2 }),
          column({ name: "monto", dataType: "i64", nullCount: 2, uniqueCount: 80, median: 30 }),
        ],
      }),
      dataset,
    );
    const impute = items.find((item) => item.id === "impute")!;
    const selection = { ...defaultProposalSelection(items), impute: true };
    // Removing duplicates took two gaps away: the profile estimate says 7.
    const preview = {
      removedRowCount: 1,
      imputedCellCount: 5,
      imputations: [
        { column: "categoria", value: "A", cellCount: 4 },
        { column: "monto", value: "30", cellCount: 1 },
      ],
      sample: { columns: [], rows: [] },
    };

    expect(proposalItemTitle(impute, selection, preview)).toBe("Rellenar 5 nulos en 2 columnas");
    expect(imputationExamples(preview)).toEqual([
      { column: "categoria", before: null, after: "A · 4 celdas" },
      { column: "monto", before: null, after: "30 · 1 celda" },
    ]);
    expect(proposalItemTitle(impute, selection, { removedRowCount: 0, imputedCellCount: 0, imputations: [], sample: { columns: [], rows: [] } })).toBe(
      "Rellenar nulos: no queda ninguno tras los demás cambios",
    );
  });
});

describe("numeric typing (RV18 / FUN-07)", () => {
  const typedProfile = profile({
    columns: [
      column({ name: "Quantity", suggestedType: "integer", invalidTypeCount: 0 }),
      column({ name: "UnitPrice", suggestedType: "decimal", invalidTypeCount: 0 }),
      column({ name: "InvoiceNo", suggestedType: "integer", invalidTypeCount: 9291 }),
      column({ name: "CustomerID", suggestedType: "integer", invalidTypeCount: 0 }),
      column({ name: "telefono", suggestedType: "integer", invalidTypeCount: 0, privacySignal: "phone" }),
      column({ name: "cantidad", dataType: "i64", suggestedType: null }),
    ],
  });

  it("proposes typing only fully numeric text columns that are not keys or personal data", () => {
    const items = buildPrepareProposal(typedProfile, dataset);
    const types = items.find((item) => item.id === "types");
    expect(types?.title).toBe("Convertir 2 columnas a número");
    expect(types?.columns?.map((entry) => entry.name)).toEqual(["Quantity", "UnitPrice"]);
    expect(types?.examples.map((example) => `${example.column}: ${example.after}`)).toEqual([
      "Quantity: Entero",
      "UnitPrice: Decimal",
    ]);
  });

  it("comes checked, because no value changes, and sends the exact columns", () => {
    const items = buildPrepareProposal(typedProfile, dataset);
    const selection = defaultProposalSelection(items);
    expect(selection.types).toBe(true);
    expect(proposalOptions(items, selection).castColumns).toEqual(["Quantity", "UnitPrice"]);
    expect(proposalOptions(items, { ...selection, types: false }).castColumns).toBeUndefined();
  });

  it("types a column whose only non-numbers are «sin dato» markers, while they are converted", () => {
    const withMarkers = profile({
      columns: [
        column({ name: "lat1", suggestedType: "decimal", invalidTypeCount: 0, sentinelCount: 1200 }),
        column({ name: "precio", suggestedType: "integer", invalidTypeCount: 0 }),
      ],
    });
    const items = buildPrepareProposal(withMarkers, dataset);
    const types = items.find((item) => item.id === "types")!;
    const selection = defaultProposalSelection(items);
    expect(selection.sentinels).toBe(true);
    expect(proposalItemTitle(types, selection)).toBe("Convertir 2 columnas a número");
    expect(proposalOptions(items, selection).castColumns).toEqual(["lat1", "precio"]);

    // Without converting the markers, «NA» stays text and the column cannot type.
    const keepMarkers = { ...selection, sentinels: false };
    expect(proposalItemTitle(types, keepMarkers)).toBe("Convertir «precio» a número");
    expect(proposalOptions(items, keepMarkers).castColumns).toEqual(["precio"]);
  });

  it("does not count the numeric change when every column waits on the markers", () => {
    const onlyMarkers = profile({
      columns: [column({ name: "lat1", suggestedType: "decimal", invalidTypeCount: 0, sentinelCount: 10 })],
    });
    const items = buildPrepareProposal(onlyMarkers, dataset);
    const types = items.find((item) => item.id === "types")!;
    const keepMarkers = { ...defaultProposalSelection(items), sentinels: false };
    expect(proposalItemTitle(types, keepMarkers)).toBe("Convertir a número: requiere convertir los marcadores «sin dato»");
    expect(selectedProposalCount(items, keepMarkers)).toBe(selectedProposalCount(items, { ...keepMarkers, types: false }));
  });
});

describe("proposal selection", () => {
  it("leaves imputation unchecked: inventing values is an explicit decision", () => {
    const items = buildPrepareProposal(profile({ duplicateRowCount: 2 }), dataset);
    expect(defaultProposalSelection(items)).toMatchObject({ trim: true, duplicates: true, impute: false });
  });

  it("maps the selection to one safe-corrections request with the announced columns", () => {
    const items = buildPrepareProposal(profile({ duplicateRowCount: 2 }), dataset);
    const selection = { ...defaultProposalSelection(items), trim: false, impute: true };
    expect(selectedProposalCount(items, selection)).toBe(2);
    expect(proposalOptions(items, selection, true)).toEqual({
      trimText: false,
      normalizeSentinels: false,
      normalizeColumnNames: true,
      removeDuplicates: true,
      imputeMissing: true,
      imputeColumns: ["ciudad", "monto"],
    });
    expect(proposalOptions(items, { ...selection, impute: false }).imputeColumns).toBeUndefined();
    expect(applyLabel(1)).toBe("Aplicar 1 cambio");
    expect(applyLabel(3)).toBe("Aplicar 3 cambios");
  });
});

describe("date typing (RV18)", () => {
  const dates: DatasetPreview = {
    ...dataset,
    columns: [
      { name: "InvoiceDate", dataType: "str" },
      { name: "alta", dataType: "str" },
      { name: "nacimiento", dataType: "str" },
    ],
    rows: [[null, "01/02/2024", "03/04/1990"], ["12/1/2010 8:26", "05/06/2024", "07/08/1991"]],
  };
  const datesProfile = profile({
    columns: [
      column({ name: "InvoiceDate", dateOrder: "mdy", dateHasTime: true }),
      column({ name: "alta", dateOrder: "ambiguous" }),
      column({ name: "nacimiento", dateOrder: "dmy", privacySignal: "name" }),
      column({ name: "notas", dateOrder: null }),
    ],
  });

  it("proposes the date columns, checked when their order is known, and never personal data", () => {
    const items = buildPrepareProposal(datesProfile, dates);
    const item = items.find((entry) => entry.id === "dates")!;

    expect(item.title).toBe("Convertir 2 columnas a fecha");
    expect(item.dateColumns).toEqual([
      { name: "InvoiceDate", order: "mdy", sample: "12/1/2010 8:26" },
      { name: "alta", order: null, sample: "01/02/2024" },
    ]);
    expect(defaultProposalSelection(items).dates).toBe(true);
    expect(proposalOptions(items, defaultProposalSelection(items)).dateColumns).toEqual([
      { column: "InvoiceDate", order: "mdy" },
    ]);
  });

  it("sends ambiguous columns only once the person says how to read them", () => {
    const items = buildPrepareProposal(datesProfile, dates);
    const selection = defaultProposalSelection(items);
    const item = items.find((entry) => entry.id === "dates")!;

    expect(proposalOptions(items, selection, false, "dmy").dateColumns).toEqual([
      { column: "InvoiceDate", order: "mdy" },
      { column: "alta", order: "dmy" },
    ]);
    expect(dateExamples(item, null)).toEqual([
      { column: "InvoiceDate", before: "12/1/2010 8:26", after: "2010-12-01 08:26" },
    ]);
    expect(dateExamples(item, "mdy")[1]).toEqual({ column: "alta", before: "01/02/2024", after: "2024-01-02" });
  });

  it("leaves the item unchecked when every date column is ambiguous", () => {
    const onlyAmbiguous = profile({ columns: [column({ name: "alta", dateOrder: "ambiguous" })] });
    const items = buildPrepareProposal(onlyAmbiguous, dates);

    expect(defaultProposalSelection(items).dates).toBe(false);
  });

  it("shows each order as an unambiguous date", () => {
    expect(dateExample("01/02/2024", "dmy")).toBe("2024-02-01");
    expect(dateExample("01/02/2024", "mdy")).toBe("2024-01-02");
    expect(dateExample("2024-12-25T10:30:00", "iso")).toBe("2024-12-25 10:30");
    expect(dateExample("12/1/10 8:26", "mdy")).toBe("2010-12-01 08:26");
    expect(dateExample("1/2/45", "dmy")).toBe("1945-02-01");
    expect(dateExample("pendiente", "dmy")).toBeNull();
  });
});

describe("trim count (UX-01)", () => {
  it("says how many cells trimming changes and leaves the item out when none would", () => {
    const withSpaces = profile({
      columns: [
        column({ name: "ciudad", untrimmedCount: 1204 }),
        column({ name: "estado", untrimmedCount: 1 }),
      ],
    });
    const trim = buildPrepareProposal(withSpaces, dataset).find((item) => item.id === "trim");
    expect(trim?.title).toBe(`Recortar espacios en ${(1205).toLocaleString("es-ES")} celdas`);

    const clean = profile({ columns: [column({ name: "ciudad", untrimmedCount: 0 })] });
    expect(buildPrepareProposal(clean, dataset).some((item) => item.id === "trim")).toBe(false);
  });

  it("keeps the generic item for profiles saved before the count existed", () => {
    const older = profile({ columns: [column({ name: "ciudad", untrimmedCount: null })] });
    expect(buildPrepareProposal(older, dataset).find((item) => item.id === "trim")?.title)
      .toBe("Recortar espacios al inicio y al final del texto");
  });
});

describe("identifier names (FUN-22)", () => {
  it("recognises the key word first or last, in Spanish and English order", () => {
    for (const name of ["id_cliente", "codigo_postal", "num_factura", "num_status", "num_cliente", "ref_pedido", "CustomerID", "vm_id", "InvoiceNo", "StockCode"]) {
      expect(looksLikeIdentifier(name), name).toBe(true);
    }
    for (const name of ["importe", "no_contesta", "numero_de_hijos", "cantidad", "num_executed_instructions", "NumCompaniesWorked", "num_hijos"]) {
      expect(looksLikeIdentifier(name), name).toBe(false);
    }
  });
});

describe("números escritos con moneda, miles, porcentaje o algún texto", () => {
  const written = { invalidCount: 0, invalidExamples: [], sample: { before: "RD$ 5,374.50", after: "5374.5" }, percent: false };
  const money = profile({
    columns: [
      column({ name: "monto", writtenNumber: written }),
      column({ name: "descuento", writtenNumber: { ...written, sample: { before: "26.9%", after: "0.269" }, percent: true } }),
      column({ name: "cantidad", writtenNumber: {
        invalidCount: 7, invalidExamples: [{ value: "ver nota", cellCount: 4 }, { value: "?!", cellCount: 1 }], sample: null, percent: false,
      } }),
      column({ name: "codigo", writtenNumber: written }),
      column({ name: "telefono", privacySignal: "phone", writtenNumber: written }),
    ],
  });

  it("enseña el valor real y el número que será, sin tocar claves ni datos personales", () => {
    const items = buildPrepareProposal(money, dataset);
    const types = items.find(({ id }) => id === "types")!;
    expect(types.title).toBe("Convertir 2 columnas a número");
    expect(types.hint).toContain("25 % es 0,25");
    expect(types.examples).toEqual([
      { column: "monto", before: "RD$ 5,374.50", after: "5374,5" },
      { column: "descuento", before: "26.9%", after: "0,269" },
    ]);
    const options = proposalOptions(items, defaultProposalSelection(items));
    expect(options.castColumns).toEqual(["monto", "descuento"]);
    expect(options.nullifyColumns).toBeUndefined();
  });

  it("propone sin marcar la columna que perdería textos y dice cuáles", () => {
    const items = buildPrepareProposal(money, dataset);
    const item = items.find(({ id }) => id === "textNumbers")!;
    expect(item.title).toBe("Convertir «cantidad» a número sin 7 textos");
    expect(item.warning).toBe("Textos como «ver nota» pasan a ser nulos.");
    expect(item.hint).toContain("hay 2 celdas más con texto");
    expect(item.examples[0]).toEqual({ column: "cantidad", before: "ver nota", after: null, cells: "4 celdas" });
    const selection = defaultProposalSelection(items);
    expect(selection.textNumbers).toBe(false);
    expect(proposalOptions(items, { ...selection, textNumbers: true }).nullifyColumns).toEqual(["cantidad"]);
  });

  it("lee las fechas con el mes en letra como el motor", () => {
    expect(dateExample("9 jul 2025", "dmy")).toBe("2025-07-09");
    expect(dateExample("1 de septiembre de 2025", "dmy")).toBe("2025-09-01");
    expect(dateExample("28-ENE-25 8:30", "dmy")).toBe("2025-01-28 08:30");
    expect(dateExample("Dec 3, 2025", "mdy")).toBe("2025-12-03");
  });
});

describe("unir valores escritos de otra forma", () => {
  const withVariants = profile({
    columns: [
      column({ name: "ciudad", valueVariants: [
        { value: "Medellín", variants: [{ value: "MEDELLÍN", cellCount: 5 }, { value: "medellin", cellCount: 1 }] },
        { value: "Cali", variants: [{ value: "cali", cellCount: 2 }] },
      ] }),
      column({ name: "codigo_postal", valueVariants: [{ value: "a1", variants: [{ value: "A1", cellCount: 3 }] }] }),
      column({ name: "nombre", privacySignal: "name", valueVariants: [{ value: "Ana", variants: [{ value: "ana", cellCount: 3 }] }] }),
    ],
  });

  it("lista cada valor con su destino, deja fuera claves y datos personales y no viene marcada", () => {
    const items = buildPrepareProposal(withVariants, dataset);
    const item = items.find(({ id }) => id === "variants")!;
    expect(item.title).toBe("Unir 3 valores escritos de otra forma en «ciudad»");
    expect(item.warning).toBe("«MEDELLÍN» y «medellin» pasan a «Medellín», y 1 grupo más en «Ver».");
    expect(item.examples).toEqual([
      { column: "ciudad", before: "MEDELLÍN", after: "Medellín · 5 celdas" },
      { column: "ciudad", before: "medellin", after: "Medellín · 1 celda" },
      { column: "ciudad", before: "cali", after: "Cali · 2 celdas" },
    ]);
    const selection = defaultProposalSelection(items);
    expect(selection.variants).toBe(false);
    expect(proposalOptions(items, selection).mergeValues).toBeUndefined();
    expect(proposalOptions(items, { ...selection, variants: true }).mergeValues).toEqual([{
      column: "ciudad",
      replacements: [
        { from: "MEDELLÍN", to: "Medellín" },
        { from: "medellin", to: "Medellín" },
        { from: "cali", to: "Cali" },
      ],
    }]);
  });

  it("no propone nada sin variantes ni con un perfil guardado antes", () => {
    expect(buildPrepareProposal(profile(), dataset).some(({ id }) => id === "variants")).toBe(false);
  });
});

describe("«Importe» = cantidad × precio", () => {
  const sales: DatasetPreview = {
    ...dataset,
    columns: [{ name: "Quantity", dataType: "i64" }, { name: "UnitPrice", dataType: "f64" }],
    rows: [["6", "2.55"], [null, "1"], ["3", "3.39"]],
  };
  const salesProfile = (names: [string, string][], overrides: Partial<DatasetProfile> = {}) => profile({
    columns: names.map(([name, dataType]) => column({ name, dataType, uniqueCount: 50 })),
    ...overrides,
  });
  const amountOf = (items: ReturnType<typeof buildPrepareProposal>) => items.find((item) => item.id === "amount");

  it("is offered checked for one quantity and one unit price, with real examples", () => {
    const items = buildPrepareProposal(salesProfile([["Quantity", "i64"], ["UnitPrice", "f64"]]), sales);
    const selection = defaultProposalSelection(items);
    expect(amountOf(items)?.title).toBe("Añadir «Importe» = Quantity × UnitPrice");
    expect(amountOf(items)?.examples[0]).toEqual({ column: "Importe", before: "6 × 2,55", after: "15,30" });
    expect(selection.amount).toBe(true);
    expect(proposalOptions(items, selection).lineAmount).toEqual({ quantity: "Quantity", price: "UnitPrice", name: "Importe" });
  });

  it("is offered unchecked, with the reason, when the price does not say it is per unit", () => {
    const items = buildPrepareProposal(salesProfile([["cantidad", "i64"], ["precio", "f64"]]), sales);
    expect(defaultProposalSelection(items).amount).toBe(false);
    expect(amountOf(items)?.optIn).toContain("«precio»");
  });

  it.each([
    [[["Units Sold", "i64"], ["Price", "f64"]]],
    [[["Quantity", "i64"], ["UnitPrice", "f64"], ["TotalAmount", "f64"]]],
    [[["Quantity", "i64"], ["qty", "i64"], ["UnitPrice", "f64"]]],
    [[["Quantity", "str"], ["UnitPrice", "f64"]]],
  ] as [[string, string][]][])("is not offered for %j", (names) => {
    expect(amountOf(buildPrepareProposal(salesProfile(names), sales))).toBeUndefined();
  });

  it("needs the conversion of a text column in the same plan", () => {
    const items = buildPrepareProposal(profile({
      columns: [
        column({ name: "Quantity", dataType: "str", suggestedType: "integer", invalidTypeCount: 0 }),
        column({ name: "UnitPrice", dataType: "f64" }),
      ],
    }), sales);
    const selection = defaultProposalSelection(items);
    expect(proposalOptions(items, selection).lineAmount).toBeDefined();

    const without = { ...selection, types: false };
    const amount = amountOf(items);
    expect(amount && proposalItemTitle(amount, without)).toBe("Añadir «Importe»: requiere convertir «Quantity» a número");
    expect(proposalOptions(items, without).lineAmount).toBeUndefined();
    expect(selectedProposalCount(items, without)).toBe(0);
    expect(uncheckedProposalNote(items, without, null, (item) => item.title)).toContain("no cuenta mientras no conviertas «Quantity»");
  });
});

describe("filas duplicadas y marcadores", () => {
  const repeated = (keyUniques: number) => profile({
    duplicateRowCount: 10,
    columns: [
      column({ name: "InvoiceNo", uniqueCount: keyUniques }),
      column({ name: "Quantity", dataType: "i64", uniqueCount: 5 }),
    ],
  });

  it("leaves them unchecked when equal lines of a sale may be real", () => {
    const items = buildPrepareProposal(repeated(40), dataset);
    expect(defaultProposalSelection(items).duplicates).toBe(false);
    expect(uncheckedProposalNote(items, defaultProposalSelection(items), null, (item) => item.title)).toContain(
      "«Quitar 10 filas duplicadas» viene sin marcar porque dos líneas iguales de una venta pueden ser reales: mira los ejemplos en «Ver»",
    );
  });

  it("keeps them checked when a column tells every row apart", () => {
    expect(defaultProposalSelection(buildPrepareProposal(repeated(90), dataset)).duplicates).toBe(true);
  });

  it("lists the markers found per column with their cells", () => {
    const items = buildPrepareProposal(profile({
      columns: [column({ name: "Description", sentinelCount: 47, sentinelTexts: [{ value: "?", cellCount: 47 }] })],
    }), dataset);
    expect(items.find((item) => item.id === "sentinels")?.examples).toEqual([
      { column: "Description", before: "?", after: null, cells: "47 celdas" },
    ]);
  });
});

describe("cambios que van antes que los demás", () => {
  const messy = (totalRows: DatasetProfile["totalRows"]) => profile({
    totalRows,
    columns: [
      column({ name: "ciudad", encodingIssueCount: 3, nullCount: 2, uniqueCount: 2 }),
      column({ name: "notas", nullCount: 100 }),
      column({ name: "extra", nullCount: 100 }),
    ],
  });

  it("propone quitar los totales que cuadran, los acentos rotos y las columnas vacías", () => {
    const items = buildPrepareProposal(messy({ count: 2, exact: true }), dataset);
    // «ciudad» only misses in the two totals: there is nothing to fill.
    expect(items.some((item) => item.id === "impute")).toBe(false);
    expect(items.slice(0, 3).map((item) => item.title)).toEqual([
      "Quitar 2 filas de total",
      "Corregir acentos rotos en 3 celdas",
      "Quitar 2 columnas vacías",
    ]);
    const selection = defaultProposalSelection(items);
    expect(firstChanges(items, selection)).toEqual([
      { change: "totalRows", columns: [] },
      { change: "encoding", columns: ["ciudad"] },
      { change: "emptyColumns", columns: ["notas", "extra"] },
    ]);
    expect(firstChanges(items, { ...selection, encoding: false }).map((item) => item.change)).toEqual(["totalRows", "emptyColumns"]);
  });

  it("deja sin marcar un total que no suma lo de arriba y dice por qué", () => {
    const items = buildPrepareProposal(messy({ count: 1, exact: false }), dataset);
    const selection = defaultProposalSelection(items);
    expect(selection.totalRows).toBe(false);
    expect(uncheckedProposalNote(items, selection, null, (item) => item.title)).toContain("no suma exactamente las filas de arriba");
  });

  it("una tarea solo quita las columnas vacías que ya se quitaron con ella", () => {
    const items = buildPrepareProposal(messy(undefined), dataset);
    const cleaning = (columns: string[]) => ({
      accepted: [{ change: "emptyColumns" as const, columns }], declined: [], dateOrders: [], normalizeColumnNames: false, recipeFirst: false,
    });
    expect(savedProposalSelection(items, cleaning(["notas", "extra"])).emptyColumns).toBe(true);
    // Full last month, empty in this one: the report still needs it.
    expect(savedProposalSelection(items, cleaning(["notas"])).emptyColumns).toBe(false);
  });

  it("una tarea no marca un total que esta vez no suma lo de arriba", () => {
    const cleaning = { accepted: [{ change: "totalRows" as const, columns: [] }], declined: [], dateOrders: [], normalizeColumnNames: false, recipeFirst: false };
    const marked = (exact: boolean) => savedProposalSelection(buildPrepareProposal(messy({ count: 1, exact }), dataset), cleaning).totalRows;
    expect([marked(true), marked(false)]).toEqual([true, false]);
  });

  it("no quita columnas cuando no quedaría ninguna", () => {
    const items = buildPrepareProposal(profile({ columns: [column({ name: "notas", nullCount: 100 })] }), dataset);
    expect(items.some((item) => item.id === "emptyColumns")).toBe(false);
  });
});
