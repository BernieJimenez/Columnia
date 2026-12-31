// Builds the one-click Preparar proposal from the current profile. Every item
// maps to an option of apply_safe_corrections, so the whole proposal is
// published (and undone) as one revision. Nothing here applies changes: the
// user always confirms with a click.
import type {
  CleaningChange,
  ColumnProfile,
  DatasetPreview,
  DatasetProfile,
  DateColumnPlan,
  LineAmount,
  SafeCorrectionOptions,
  SafeCorrectionsPreview,
  TaskCleaning,
  ValueMerge,
} from "../../bridge";
import { formatDecimal } from "../../format";
import { isNumericType, isTextType } from "../../dataTypes";
import { ROW_AUDIT_COLUMN } from "../../rowAudit";

export type ProposalItemId = CleaningChange;

/** Changes with their own command, which run before the plan of the others. */
const FIRST_CHANGES = ["totalRows", "encoding", "emptyColumns"] as const satisfies readonly ProposalItemId[];
export type FirstChange = (typeof FIRST_CHANGES)[number];

export type DateOrder = DateColumnPlan["order"];

/** A column the proposal types as a date; `order` is null while its values are ambiguous. */
interface ProposalDateColumn {
  name: string;
  order: DateOrder | null;
  /** A real value of the column, to show before and after. */
  sample: string | null;
}

interface ProposalExample {
  column: string;
  before: string | null;
  /** Null: the cell becomes a null, in `cells` cells. */
  after: string | null;
  cells?: string;
}

/** A column the imputation will fill: its gaps and the «sin dato» markers that become gaps. */
interface ProposalColumn {
  name: string;
  missing: number;
  sentinels: number;
}

export interface ProposalItem {
  id: ProposalItemId;
  title: string;
  hint: string;
  /** What the person must know before accepting; always visible on the row. */
  warning?: string;
  examples: ProposalExample[];
  /** Only for "impute", "types" and "textNumbers": the exact columns sent to the engine. */
  columns?: ProposalColumn[];
  /** Only for "dates". */
  dateColumns?: ProposalDateColumn[];
  /** Only for "variants": the exact replacements sent to the engine. */
  merges?: ValueMerge[];
  /** Why it comes unchecked although it is offered; the person decides. */
  optIn?: string;
  /** Only for "variants": they differ only in capitals or spaces. */
  safe?: boolean;
  /** Only for "amount": what is sent to the engine. */
  lineAmount?: LineAmount;
  /** Only for "amount": the changes that must type its columns first. */
  needs?: ColumnConversion[];
}

/** A column that is a number only if the change `via` types it. */
interface ColumnConversion {
  column: string;
  via: "types" | "textNumbers";
  /** It also needs its «sin dato» markers converted. */
  sentinels: boolean;
}

export type ProposalSelection = Record<ProposalItemId, boolean>;

const MAX_EXAMPLES = 3;
/** Filling more than this share of a column invents too much of it. */
const MAX_IMPUTED_SHARE = 0.05;
/** A text column is a category (and its mode meaningful) only with few, short values. */
const MAX_CATEGORY_VALUES = 50;
const MAX_CATEGORY_SHARE = 0.05;
const MAX_CATEGORY_LENGTH = 40;
const IDENTIFIER_WORDS = new Set(["id", "code", "codigo", "cod", "no", "nro", "num", "number", "key", "clave", "uuid", "ref", "sku"]);

function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString("es-ES")} ${count === 1 ? one : many}`;
}

function nameWords(name: string): string[] {
  return name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .toLowerCase()
    .split(/[^a-z0-9áéíóúñ]+/)
    .filter(Boolean);
}

const QUANTITY_NAMES = new Set(["quantity", "qty", "cantidad", "unidades", "units", "uds"]);
/** True: the name says it is the price of one unit. */
const PRICE_NAMES = new Map([["unitprice", true], ["preciounitario", true], ["preciounit", true], ["price", false], ["precio", false]]);
const AMOUNT_WORDS = new Set(["importe", "total", "amount", "revenue", "ventas", "sales"]);

/** «Unit_Price» and «unit price» are the same name. */
function plainName(name: string): string {
  return name.normalize("NFD").toLowerCase().replace(/[^a-z0-9]/g, "");
}

/**
 * Two equal lines of a sale can both be real (the same article rung twice):
 * there is a quantity or an amount, and no column tells the rows apart.
 */
function mayRepeatForReal(profile: DatasetProfile): boolean {
  const sale = profile.columns.some((column) => nameWords(column.name)
    .some((word) => QUANTITY_NAMES.has(word) || AMOUNT_WORDS.has(word)));
  const distinctRows = profile.rowCount - profile.duplicateRowCount;
  return sale && !profile.columns.some((column) => column.name !== ROW_AUDIT_COLUMN
    && column.nullCount === 0 && column.uniqueCount >= distinctRows);
}

/** «6», «2,55», «15,30». */
function factorText(value: number): string {
  return value.toLocaleString("es-ES", { maximumFractionDigits: 4 });
}

function amountText(value: number): string {
  return value.toLocaleString("es-ES", { minimumFractionDigits: 2, maximumFractionDigits: 4 });
}

function amountExamples(dataset: DatasetPreview, amount: LineAmount): ProposalExample[] {
  const indexes = [amount.quantity, amount.price].map((name) => dataset.columns.findIndex((column) => column.name === name));
  const examples: ProposalExample[] = [];
  for (const row of dataset.rows) {
    const [quantity = NaN, price = NaN] = indexes.map((index) => Number(row[index]?.trim() || NaN));
    if (!Number.isFinite(quantity) || !Number.isFinite(price)) continue;
    examples.push({ column: amount.name, before: `${factorText(quantity)} × ${factorText(price)}`, after: amountText(quantity * price) });
    if (examples.length === MAX_EXAMPLES) break;
  }
  return examples;
}

/**
 * «Importe» = quantity × unit price, only when the names leave no doubt: one
 * column of each, both numbers (now or after this plan) and no amount yet.
 */
function amountItem(columns: ColumnProfile[], dataset: DatasetPreview, items: ProposalItem[]): ProposalItem | null {
  const [quantity, ...moreQuantities] = columns.filter((column) => QUANTITY_NAMES.has(plainName(column.name)));
  const [price, ...morePrices] = columns.filter((column) => PRICE_NAMES.has(plainName(column.name)));
  if (!quantity || !price || moreQuantities.length > 0 || morePrices.length > 0) return null;
  if (columns.some((column) => nameWords(column.name).some((word) => AMOUNT_WORDS.has(word)))) return null;
  const needs: ColumnConversion[] = [];
  for (const column of [quantity, price]) {
    if (isNumericType(column.dataType)) continue;
    const conversion = (["types", "textNumbers"] as const).flatMap((via) => {
      const listed = items.find((item) => item.id === via)?.columns?.find((candidate) => candidate.name === column.name);
      return listed ? [{ column: column.name, via, sentinels: listed.sentinels > 0 }] : [];
    })[0];
    if (!conversion) return null;
    needs.push(conversion);
  }
  const lineAmount = { quantity: quantity.name, price: price.name, name: "Importe" };
  return {
    id: "amount",
    title: `Añadir «${lineAmount.name}» = ${quantity.name} × ${price.name}`,
    hint: `Columna nueva al final con ${quantity.name} × ${price.name}; las demás no cambian. Si falta uno de los dos, queda nula.`,
    ...(PRICE_NAMES.get(plainName(price.name))
      ? {}
      : { optIn: `«${price.name}» no dice si es el precio de una unidad o el de toda la línea: márcalo solo si es de una unidad` }),
    lineAmount,
    needs,
    examples: amountExamples(dataset, lineAmount),
  };
}

/** The columns of «Importe» this selection would leave as text. */
function unconvertedColumns(item: ProposalItem, selection: ProposalSelection): string[] {
  return (item.needs ?? [])
    .filter((need) => !selection[need.via] || (need.sentinels && !selection.sentinels))
    .map((need) => need.column);
}

function quoted(names: string[]): string {
  return names.map((name) => `«${name}»`).join(" y ");
}

/**
 * A key word first or last names a key: «CustomerID», «vm_id», «InvoiceNo» in
 * English order, and «id_cliente», «codigo_postal», «num_factura» in Spanish
 * order (FUN-22). «num» first with a plural counts things: «num_hijos»,
 * «NumCompaniesWorked», «num_executed_instructions».
 */
export function looksLikeIdentifier(name: string): boolean {
  const words = nameWords(name);
  const first = words[0];
  const last = words.at(-1);
  // «no» only names a key at the end («InvoiceNo»); first it is usually a
  // negation («no_contesta»).
  return (last !== undefined && IDENTIFIER_WORDS.has(last))
    || (first !== undefined && first !== "no" && IDENTIFIER_WORDS.has(first)
      && !(first === "num" && [words[1], last].some((word) => /[^sui]s$/.test(word ?? ""))));
}

/**
 * The one-click proposal only fills small gaps in measures and short
 * categories (RV17 / FUN-03). Filling an identifier, a person's name, a date
 * or free text with the median or the most frequent value fabricates data
 * that cannot be told apart from real values.
 */
function isImputable(column: ColumnProfile, { rowCount, totalRows }: DatasetProfile): boolean {
  if (column.name === ROW_AUDIT_COLUMN) return false;
  const missing = column.nullCount + (column.sentinelCount ?? 0);
  // The gaps of the total rows go with them.
  if (missing <= (totalRows?.count ?? 0) || rowCount === 0 || missing / rowCount > MAX_IMPUTED_SHARE) return false;
  // Numbers and dates written as text have their own change; their most
  // frequent text would be a poor gap filler.
  if (column.writtenNumber || (isTextType(column.dataType) && column.dateOrder)) return false;
  if (column.privacySignal || column.suggestedType === "date" || looksLikeIdentifier(column.name)) return false;
  const observed = rowCount - column.nullCount;
  if (isNumericType(column.dataType)) return observed > 0 && column.median !== null;
  return isCategoryColumn(column, rowCount);
}

/** A text column of few, short, repeated values: its most frequent value means something. */
export function isCategoryColumn(column: ColumnProfile, rowCount: number): boolean {
  if (!isTextType(column.dataType)) return false;
  const observed = rowCount - column.nullCount;
  return (
    column.uniqueCount < observed
    && column.uniqueCount <= MAX_CATEGORY_VALUES
    && column.uniqueCount / Math.max(observed, 1) <= MAX_CATEGORY_SHARE
    && (column.averageLength ?? 0) <= MAX_CATEGORY_LENGTH
  );
}

/**
 * What «Rellenar nulos» of the proposal fills, as its title says: the gaps
 * and the «sin dato» markers it converts into gaps first.
 */
export function proposalImputeCells(item: ProposalItem): number {
  return (item.columns ?? []).reduce((sum, column) => sum + column.missing + column.sentinels, 0);
}

/** One column that «Rellenar nulos» of the proposal fills. */
interface ProposalImputeColumnFigures {
  column: string;
  /** Nulls it fills. */
  nulls: number;
  /** «sin dato» markers the proposal first turns into nulls, then fills. */
  markers: number;
  /** nulls + markers: the cells that receive a value. */
  cells: number;
}

interface ProposalImputeFigures {
  columns: ProposalImputeColumnFigures[];
  nulls: number;
  markers: number;
  /** The figure of the item's title before the engine's simulation. */
  cells: number;
}

/**
 * The figures of the proposal's «Rellenar nulos» item, per column, from the
 * profile alone: the same columns and counts `buildPrepareProposal` uses, so
 * Revisar and Preparar quote the same number. Empty when nothing is filled.
 */
export function proposalImputeFigures(profile: DatasetProfile): ProposalImputeFigures {
  const columns = profile.columns
    .filter((column) => isImputable(column, profile))
    .map((column) => {
      const nulls = column.nullCount;
      const markers = column.sentinelCount ?? 0;
      return { column: column.name, nulls, markers, cells: nulls + markers };
    });
  return {
    columns,
    nulls: columns.reduce((sum, column) => sum + column.nulls, 0),
    markers: columns.reduce((sum, column) => sum + column.markers, 0),
    cells: columns.reduce((sum, column) => sum + column.cells, 0),
  };
}

/** A text column that may hold quantities: not a key, personal data or dates. */
function mayBeQuantity(column: ColumnProfile): boolean {
  return (
    column.name !== ROW_AUDIT_COLUMN
    && isTextType(column.dataType)
    && !column.privacySignal
    && !looksLikeIdentifier(column.name)
  );
}

/**
 * A text column the engine can type without losing anything (RV18 / FUN-07):
 * every value is a number, plain or written with a currency, thousands or
 * percent signs. Rust checks it again (and skips leading-zero codes) before
 * converting.
 */
function isTypeable(column: ColumnProfile): boolean {
  const plain = (column.suggestedType === "integer" || column.suggestedType === "decimal")
    && column.invalidTypeCount === 0;
  return mayBeQuantity(column) && (plain || column.writtenNumber?.invalidCount === 0);
}

/** «5374.5» of the engine as the interface writes numbers: «5.374,5». */
function shownNumber(text: string): string {
  return formatDecimal(Number(text), text.split(".")[1]?.length ?? 0);
}

/** What «Convertir a número» does to one column, with a real value when it is written with signs. */
function typeExample(column: ColumnProfile): ProposalExample {
  const sample = column.writtenNumber?.sample;
  return sample
    ? { column: column.name, before: sample.before, after: shownNumber(sample.after) }
    : { column: column.name, before: "Texto", after: column.suggestedType === "integer" ? "Entero" : "Decimal" };
}

/** Whether the proposal offers this column as numbers written with signs or among a few texts. */
export function isOfferedAsWrittenNumber(column: ColumnProfile): boolean {
  return column.writtenNumber !== undefined && !column.dateOrder && mayBeQuantity(column);
}

/** Columns of numbers with a few texts, which are lost: the person decides (never checked by itself). */
function textNumbersItem(columns: ColumnProfile[]): ProposalItem | null {
  const listed = columns.flatMap((column) => {
    const written = column.writtenNumber;
    return isOfferedAsWrittenNumber(column) && written && written.invalidCount > 0 ? [{ column, written }] : [];
  });
  if (listed.length === 0) return null;
  const texts = listed.reduce((sum, { written }) => sum + written.invalidCount, 0);
  const shown = listed.reduce((sum, { written }) => (
    sum + written.invalidExamples.reduce((cells, example) => cells + example.cellCount, 0)
  ), 0);
  const first = listed[0]?.written.invalidExamples[0]?.value;
  return {
    id: "textNumbers",
    title: `Convertir ${columnsPhrase(listed.map(({ column }) => column.name))} a número sin ${plural(texts, "texto", "textos")}`,
    warning: `${first === undefined ? "Esos textos" : texts === 1 ? `«${first}»` : `Textos como «${first}»`} ${texts === 1 ? "pasa a ser nulo" : "pasan a ser nulos"}.`,
    hint: `Casi todos sus valores son números.${texts > shown ? ` Además de estos hay ${plural(texts - shown, "celda más con texto", "celdas más con texto")}.` : ""}`,
    columns: listed.map(({ column }) => ({ name: column.name, missing: 0, sentinels: column.sentinelCount ?? 0 })),
    examples: listed.flatMap(({ column, written }) => written.invalidExamples.map((example) => ({
      column: column.name,
      before: example.value,
      after: null,
      cells: plural(example.cellCount, "celda", "celdas"),
    }))),
  };
}

/** Text columns whose every value is a date (RV18); keys and personal data stay as they are. */
function isDateable(column: ColumnProfile): boolean {
  return (
    column.name !== ROW_AUDIT_COLUMN
    && isTextType(column.dataType)
    && column.dateOrder !== null
    && column.dateOrder !== undefined
    && !column.privacySignal
  );
}

/** «Convertir «importe» a número» for one column, «Convertir 3 columnas a número» for more. */
function columnsPhrase(names: string[]): string {
  return names.length === 1 ? `«${names[0] ?? ""}»` : plural(names.length, "columna", "columnas");
}

function datesTitle(names: string[]): string {
  return `Convertir ${columnsPhrase(names)} a fecha`;
}

function sampleValue(dataset: DatasetPreview, name: string): string | null {
  const index = dataset.columns.findIndex((column) => column.name === name);
  if (index < 0) return null;
  for (const row of dataset.rows) {
    const value = row[index];
    if (value !== null && value !== undefined && value.trim() !== "") return value;
  }
  return null;
}

const MONTH_STARTS = [["ene", "jan"], ["feb"], ["mar"], ["abr", "apr"], ["may"], ["jun"], ["jul"], ["ago", "aug"], ["sep", "set"], ["oct"], ["nov"], ["dic", "dec"]];

/** Same rule as the engine for two-digit years (Excel's): 00-29 is 20xx. */
function fullYear(year: string): string {
  return year.length === 2 ? `${Number(year) < 30 ? "20" : "19"}${year}` : year;
}

/** «9 jul 2025» or «Jul 9, 2025»: the engine already said it is a date in this order. */
function namedMonthDate(value: string, order: DateOrder): string | null {
  const [, date = "", time] = /^(.*?)(?: (\d{1,2}:\d{2})[\d:.]*)?$/.exec(value.trim()) ?? [];
  const parts = date.split(/[ ,./-]+/).filter((part) => part !== "" && part !== "de" && part !== "del");
  const [first = "", second = "", year = ""] = parts;
  const [day, name] = order === "mdy" ? [second, first] : [first, second];
  const month = MONTH_STARTS.findIndex((starts) => starts.some((start) => name.toLowerCase().startsWith(start))) + 1;
  if (parts.length !== 3 || month === 0) return null;
  return `${fullYear(year)}-${String(month).padStart(2, "0")}-${day.padStart(2, "0")}${time ? ` ${time.padStart(5, "0")}` : ""}`;
}

/** How a date value reads once typed, in an order nobody can misread: 2010-12-01 08:26. */
export function dateExample(value: string, order: DateOrder): string | null {
  const named = namedMonthDate(value, order);
  if (named) return named;
  const [datePart = "", timePart] = value.trim().split(/[T ]/, 2);
  const separator = datePart.match(/[/.-]/)?.[0];
  if (!separator) return null;
  const parts = datePart.split(separator);
  if (parts.length !== 3) return null;
  const [year = "", month = "", day = ""] = order === "iso"
    ? [parts[0], parts[1], parts[2]]
    : order === "dmy" ? [parts[2], parts[1], parts[0]] : [parts[2], parts[0], parts[1]];
  const pad = (text: string) => text.padStart(2, "0");
  const date = `${fullYear(year)}-${pad(month)}-${pad(day)}`;
  if (!timePart) return date;
  const [hours = "00", minutes] = timePart.split(":");
  return `${date} ${pad(hours)}:${pad(minutes ?? "00")}`;
}

/** The date columns that will be sent, resolving ambiguous ones with the person's answer. */
export function resolvedDateColumns(item: ProposalItem, ambiguousOrder: DateOrder | null): DateColumnPlan[] {
  return (item.dateColumns ?? []).flatMap((column) => {
    const order = column.order ?? ambiguousOrder;
    return order ? [{ column: column.name, order }] : [];
  });
}

/**
 * The dates title counts the columns that will be converted; columns whose
 * order is still unknown are named apart, so the figure matches the result
 * (FUN-24).
 */
export function datesItemTitle(item: ProposalItem, ambiguousOrder: DateOrder | null): string {
  const resolvedNames = resolvedDateColumns(item, ambiguousOrder).map((column) => column.column);
  const pendingNames = (item.dateColumns ?? []).map((column) => column.name).filter((name) => !resolvedNames.includes(name));
  const pending = pendingNames.length;
  if (pending === 0) return datesTitle(resolvedNames);
  if (resolvedNames.length === 0) {
    return `Convertir ${columnsPhrase(pendingNames)} a fecha: elige cómo se lee${pending === 1 ? "" : "n"}`;
  }
  return `${datesTitle(resolvedNames)} (${pending === 1 ? `«${pendingNames[0] ?? ""}» necesita` : plural(pending, "columna necesita", "columnas necesitan")} que elijas el orden)`;
}

export function hasAmbiguousDates(item: ProposalItem): boolean {
  return (item.dateColumns ?? []).some((column) => column.order === null);
}

/** Before and after for each date column, once its order is known. */
export function dateExamples(item: ProposalItem, ambiguousOrder: DateOrder | null): ProposalExample[] {
  return (item.dateColumns ?? []).flatMap((column) => {
    const order = column.order ?? ambiguousOrder;
    const after = order && column.sample ? dateExample(column.sample, order) : null;
    return after && column.sample ? [{ column: column.name, before: column.sample, after }] : [];
  });
}

function imputeTitle(total: number, columnCount: number): string {
  return `Rellenar ${plural(total, "nulo", "nulos")} en ${plural(columnCount, "columna", "columnas")}`;
}

function filledCells(column: ProposalColumn, includeSentinels: boolean): number {
  return column.missing + (includeSentinels ? column.sentinels : 0);
}

function trimExamples(dataset: DatasetPreview): ProposalExample[] {
  const examples: ProposalExample[] = [];
  const textColumns = dataset.columns
    .map((column, index) => ({ column, index }))
    .filter(({ column }) => isTextType(column.dataType) && column.name !== ROW_AUDIT_COLUMN);
  for (const row of dataset.rows) {
    for (const { column, index } of textColumns) {
      const value = row[index];
      if (value === null || value === undefined) continue;
      const trimmed = value.trim();
      if (trimmed !== value && trimmed !== "") {
        examples.push({ column: column.name, before: value, after: trimmed });
        if (examples.length === MAX_EXAMPLES) return examples;
      }
    }
  }
  return examples;
}

/**
 * Values that only differ in capitals, accents or inner spaces («Medellín»,
 * «medellin»). A key can tell «a1» from «A1», so keys are left alone.
 */
function variantsItem(columns: ColumnProfile[]): ProposalItem | null {
  const listed = columns
    .filter((column) => isTextType(column.dataType) && !column.privacySignal && !looksLikeIdentifier(column.name))
    .flatMap((column) => (column.valueVariants ?? []).map((group) => ({ column: column.name, ...group })));
  const first = listed[0];
  if (!first) return null;
  const names = [...new Set(listed.map((group) => group.column))];
  const replaced = listed.reduce((sum, group) => sum + group.variants.length, 0);
  const shown = first.variants.slice(0, 2).map((variant) => `«${variant.value}»`).join(" y ");
  const more = listed.length - 1;
  // Capitals and spaces do not make another word; an accent may («papa», «papá»).
  const plain = (value: string) => value.trim().replace(/\s+/g, " ").toLowerCase();
  const sameLetters = listed.every((group) => group.variants.every((variant) => plain(variant.value) === plain(group.value)));
  return {
    id: "variants",
    ...(sameLetters ? { safe: true } : {}),
    title: `Unir ${plural(replaced, "valor escrito", "valores escritos")} de otra forma en ${columnsPhrase(names)}`,
    warning: `${shown} ${first.variants.length === 1 ? "pasa" : "pasan"} a «${first.value}»${more === 0 ? "" : `, y ${plural(more, "grupo más", "grupos más")} en «Ver»`}.`,
    hint: "Solo se unen los que se distinguen por mayúsculas, tildes o espacios. Queda la forma más repetida.",
    merges: names.map((name) => ({
      column: name,
      replacements: listed
        .filter((group) => group.column === name)
        .flatMap((group) => group.variants.map((variant) => ({ from: variant.value, to: group.value }))),
    })),
    examples: listed.flatMap((group) => group.variants.map((variant) => ({
      column: group.column,
      before: variant.value,
      after: `${group.value} · ${plural(variant.cellCount, "celda", "celdas")}`,
    }))),
  };
}

export function buildPrepareProposal(profile: DatasetProfile, dataset: DatasetPreview): ProposalItem[] {
  const items: ProposalItem[] = [];
  const columns = profile.columns.filter((column) => column.name !== ROW_AUDIT_COLUMN);

  const { totalRows } = profile;
  if (totalRows) {
    items.push({
      id: "totalRows",
      title: `Quitar ${plural(totalRows.count, "fila", "filas")} de total`,
      hint: "Filas como «Total» o «Subtotal», que suman las de arriba y contarían dos veces.",
      ...(totalRows.exact ? {} : { optIn: "alguna no suma exactamente las filas de arriba: compruébala antes de quitarla" }),
      examples: [],
    });
  }
  const named = (listed: ColumnProfile[]) => listed.map((column) => ({ name: column.name, missing: 0, sentinels: 0 }));
  const broken = columns.filter((column) => (column.encodingIssueCount ?? 0) > 0);
  if (broken.length > 0) {
    const cells = broken.reduce((sum, column) => sum + (column.encodingIssueCount ?? 0), 0);
    items.push({
      id: "encoding",
      title: `Corregir acentos rotos en ${plural(cells, "celda", "celdas")}`,
      hint: `Textos como «MedellÃ­n» vuelven a ser «Medellín», en ${columnsPhrase(broken.map((column) => column.name))}.`,
      columns: named(broken),
      examples: [],
    });
  }
  const empty = columns.filter((column) => profile.rowCount > 0 && column.nullCount === profile.rowCount);
  if (empty.length > 0 && empty.length < columns.length) {
    items.push({
      id: "emptyColumns",
      title: `Quitar ${empty.length === 1 ? `la columna vacía «${empty[0]?.name ?? ""}»` : plural(empty.length, "columna vacía", "columnas vacías")}`,
      hint: `No tienen ningún valor: ${empty.map((column) => `«${column.name}»`).join(", ")}.`,
      columns: named(empty),
      examples: [],
    });
  }

  const sentinelColumns = columns.filter((column) => (column.sentinelCount ?? 0) > 0);
  if (sentinelColumns.length > 0) {
    const total = sentinelColumns.reduce((sum, column) => sum + (column.sentinelCount ?? 0), 0);
    items.push({
      id: "sentinels",
      title: `Convertir ${plural(total, "marcador", "marcadores")} «sin dato» en ${plural(sentinelColumns.length, "columna", "columnas")}`,
      hint: "Textos que significan «sin dato» pasan a ser nulos.",
      examples: sentinelColumns.flatMap((column) => (column.sentinelTexts ?? []).map((text) => ({
        column: column.name,
        before: text.value === "" ? "(texto en blanco)" : text.value,
        after: null,
        cells: plural(text.cellCount, "celda", "celdas"),
      }))),
    });
  }

  // With the profile's count the item says how many cells change and is left
  // out when none would (UX-01); older cached profiles have no count.
  const untrimmed = columns.filter((column) => isTextType(column.dataType)).map((column) => column.untrimmedCount);
  const untrimmedTotal = untrimmed.length > 0 && untrimmed.every((count) => typeof count === "number")
    ? untrimmed.reduce<number>((sum, count) => sum + (count ?? 0), 0)
    : null;
  if (
    dataset.columns.some((column) => isTextType(column.dataType) && column.name !== ROW_AUDIT_COLUMN)
    && untrimmedTotal !== 0
  ) {
    items.push({
      id: "trim",
      title: untrimmedTotal === null
        ? "Recortar espacios al inicio y al final del texto"
        : `Recortar espacios en ${plural(untrimmedTotal, "celda", "celdas")}`,
      hint: "Solo cambian las celdas con espacios sobrantes.",
      examples: trimExamples(dataset),
    });
  }

  const variants = variantsItem(columns);
  if (variants) items.push(variants);

  const typeable = columns.filter(isTypeable);
  if (typeable.length > 0) {
    items.push({
      id: "types",
      title: `Convertir ${columnsPhrase(typeable.map((column) => column.name))} a número`,
      hint: `Todos sus valores son números; así se suman, ordenan y exportan como números.${typeable.some((column) => column.writtenNumber?.percent) ? " Un porcentaje queda como fracción: 25 % es 0,25." : ""} Los identificadores no se tocan.`,
      // A column whose only non-numbers are «sin dato» markers types once
      // those markers become gaps, so it depends on that change.
      columns: typeable.map((column) => ({ name: column.name, missing: 0, sentinels: column.sentinelCount ?? 0 })),
      // Real values first: they show how a currency or a comma was read.
      examples: [...typeable]
        .sort((left, right) => Number(Boolean(right.writtenNumber)) - Number(Boolean(left.writtenNumber)))
        .map(typeExample),
    });
  }

  const textNumbers = textNumbersItem(columns);
  if (textNumbers) items.push(textNumbers);

  const dated = columns.filter(isDateable);
  if (dated.length > 0) {
    const dateColumns = dated.map((column) => ({
      name: column.name,
      order: column.dateOrder === "ambiguous" ? null : (column.dateOrder ?? null),
      sample: sampleValue(dataset, column.name),
    }));
    items.push({
      id: "dates",
      title: datesTitle(dateColumns.map((column) => column.name)),
      hint: "Todos sus valores son fechas; así se ordenan y filtran como fechas.",
      dateColumns,
      examples: [],
    });
  }

  if (profile.duplicateRowCount > 0) {
    items.push({
      id: "duplicates",
      title: `Quitar ${plural(profile.duplicateRowCount, "fila duplicada", "filas duplicadas")}`,
      hint: "Se conserva la primera de cada grupo.",
      ...(mayRepeatForReal(profile) ? { optIn: "dos líneas iguales de una venta pueden ser reales: mira los ejemplos en «Ver»" } : {}),
      examples: [],
    });
  }

  const imputable = columns.filter((column) => isImputable(column, profile));
  if (imputable.length > 0) {
    // The same figures the title quotes, through proposalImputeFigures.
    const imputeColumns = proposalImputeFigures(profile).columns.map((column) => ({
      name: column.column,
      missing: column.nulls,
      sentinels: column.markers,
    }));
    const convertsSentinels = items.some((item) => item.id === "sentinels");
    const total = imputeColumns.reduce((sum, column) => sum + filledCells(column, convertsSentinels), 0);
    items.push({
      id: "impute",
      title: imputeTitle(total, imputeColumns.length),
      warning: "Inventa valores estimados.",
      hint: "Solo huecos pequeños en números y categorías; nunca identificadores, nombres, fechas ni texto libre.",
      columns: imputeColumns,
      examples: imputable.map((column, index) => {
        const imputed = imputeColumns[index];
        const cells = plural(imputed ? filledCells(imputed, convertsSentinels) : 0, "celda", "celdas");
        return {
          column: column.name,
          before: null,
          after: isNumericType(column.dataType) && column.median !== null
            ? `mediana (${formatDecimal(column.median, Number.isInteger(column.median) ? 0 : 2)}) · ${cells}`
            : `valor más frecuente · ${cells}`,
        };
      }),
    });
  }

  const amount = amountItem(columns, dataset, items);
  if (amount) items.push(amount);

  return items;
}

export function defaultProposalSelection(items: ProposalItem[]): ProposalSelection {
  const present = new Set(items.map((item) => item.id));
  return {
    // A total that adds up exactly can be worked out again: nothing is lost.
    totalRows: items.some((item) => item.id === "totalRows" && !item.optIn),
    encoding: present.has("encoding"),
    emptyColumns: present.has("emptyColumns"),
    sentinels: present.has("sentinels"),
    trim: present.has("trim"),
    // Two spellings can be two different things («papa», «papá»): then the person decides.
    variants: items.some((item) => item.id === "variants" && item.safe),
    // Typing changes no value, only how it is stored.
    types: present.has("types"),
    // The texts among the numbers are lost: the person opts in explicitly.
    textNumbers: false,
    // Dates whose order is known change no value either; ambiguous ones wait for an answer.
    dates: items.some((item) => item.id === "dates" && resolvedDateColumns(item, null).length > 0),
    duplicates: items.some((item) => item.id === "duplicates" && !item.optIn),
    // Filling gaps invents values: the person opts in explicitly.
    impute: false,
    amount: items.some((item) => item.id === "amount" && !item.optIn),
  };
}

/** The columns a change that loses or invents values touches. */
function riskyColumns(item: ProposalItem): string[] {
  if (item.lineAmount) return [item.lineAmount.quantity, item.lineAmount.price];
  if (item.merges) return item.merges.map((merge) => merge.column);
  return (item.columns ?? []).map((column) => column.name);
}

/**
 * The proposal as a reusable task left it. What was declined stays unchecked.
 * A change that waits for the person comes checked only if every column it
 * touches is one where it was accepted: a new column is a new decision.
 */
export function savedProposalSelection(items: ProposalItem[], cleaning: TaskCleaning): ProposalSelection {
  const selection = defaultProposalSelection(items);
  const dateOrder = savedDateOrder(items, cleaning);
  for (const item of items) {
    const accepted = cleaning.accepted.find((candidate) => candidate.change === item.id);
    if (cleaning.declined.includes(item.id)) selection[item.id] = false;
    // Empty this month and full the next: the output must keep its columns.
    else if (item.id === "emptyColumns") selection.emptyColumns = (item.columns ?? []).every((column) => accepted?.columns.includes(column.name));
    else if (item.id === "dates") selection.dates = resolvedDateColumns(item, dateOrder).length > 0;
    // Totals that added up say nothing of one that does not.
    else if (item.id !== "totalRows" && accepted && riskyColumns(item).every((column) => accepted.columns.includes(column))) selection[item.id] = true;
  }
  return selection;
}

/**
 * How the task read the dates that are ambiguous in this file. There is one
 * answer for all of them, so it is only used if the task has one for each and
 * they agree.
 */
export function savedDateOrder(items: ProposalItem[], cleaning: TaskCleaning): DateOrder | null {
  const ambiguous = items.flatMap((item) => item.dateColumns ?? []).filter((column) => column.order === null);
  const orders = new Set(ambiguous.map((column) => cleaning.dateOrders.find((saved) => saved.column === column.name)?.order));
  const [order] = orders;
  return orders.size === 1 && (order === "dmy" || order === "mdy") ? order : null;
}

/** Changes the task accepted that this data still needs. */
export function savedChangesLeft(items: ProposalItem[], cleaning: TaskCleaning): boolean {
  const selection = savedProposalSelection(items, cleaning);
  return selectedProposalCount(
    items.filter((item) => cleaning.accepted.some((accepted) => accepted.change === item.id)),
    selection,
  ) > 0;
}

/**
 * The columns «Convertir a número» types with this selection: one that holds
 * «sin dato» markers only types when those markers are converted first.
 */
function typedColumns(item: ProposalItem, selection: ProposalSelection): string[] {
  return (item.columns ?? [])
    .filter((column) => selection.sentinels || column.sentinels === 0)
    .map((column) => column.name);
}

/**
 * The title shown for an item. Imputation counts come from the engine's
 * simulation of the whole selected chain when there is one (RV17 / FUN-06);
 * otherwise they are estimated from the profile and the current selection.
 */
export function proposalItemTitle(
  item: ProposalItem,
  selection: ProposalSelection,
  preview?: SafeCorrectionsPreview | null,
): string {
  if (item.id === "types" && item.columns) {
    const typed = typedColumns(item, selection);
    return typed.length === 0
      ? "Convertir a número: requiere convertir los marcadores «sin dato»"
      : `Convertir ${columnsPhrase(typed)} a número`;
  }
  // Trimming spaces can make more rows identical: the engine's simulation
  // counts the duplicates that will really go (FUN-12).
  if (item.id === "duplicates" && preview && selection.duplicates) {
    return preview.removedRowCount === 0
      ? "Quitar filas duplicadas: no queda ninguna tras los demás cambios"
      : `Quitar ${plural(preview.removedRowCount, "fila duplicada", "filas duplicadas")}`;
  }
  if (item.id === "textNumbers" && item.columns && typedColumns(item, selection).length === 0) {
    return "Convertir a número sin sus textos: requiere convertir los marcadores «sin dato»";
  }
  if (item.id === "amount" && item.lineAmount) {
    const missing = unconvertedColumns(item, selection);
    return missing.length === 0 ? item.title : `Añadir «${item.lineAmount.name}»: requiere convertir ${quoted(missing)} a número`;
  }
  if (item.id !== "impute" || !item.columns) return item.title;
  // Unchecked, the simulation fills nothing: that says nothing about its gaps.
  if (preview && selection.impute) {
    return preview.imputedCellCount === 0
      ? "Rellenar nulos: no queda ninguno tras los demás cambios"
      : imputeTitle(preview.imputedCellCount, preview.imputations.length);
  }
  const total = item.columns.reduce((sum, column) => sum + filledCells(column, selection.sentinels), 0);
  return imputeTitle(total, item.columns.length);
}

/** One row per filled column: the exact value it receives and in how many cells (RV17 / FUN-03). */
export function imputationExamples(preview: SafeCorrectionsPreview): ProposalExample[] {
  return preview.imputations.map((fill) => ({
    column: fill.column,
    before: null,
    after: `${fill.value} · ${plural(fill.cellCount, "celda", "celdas")}`,
  }));
}

export function selectedProposalCount(items: ProposalItem[], selection: ProposalSelection): number {
  // «Convertir a número» with every column waiting on the markers changes nothing.
  return items.filter((item) => selection[item.id]
    && unconvertedColumns(item, selection).length === 0
    && !((item.id === "types" || item.id === "textNumbers") && item.columns && typedColumns(item, selection).length === 0)).length;
}

/** The checked changes that run before the plan, in their order. */
export function firstChanges(items: ProposalItem[], selection: ProposalSelection): { change: FirstChange; columns: string[] }[] {
  return FIRST_CHANGES.flatMap((change) => {
    const item = items.find((candidate) => candidate.id === change);
    return item && selection[change] ? [{ change, columns: item.columns?.map((column) => column.name) ?? [] }] : [];
  });
}

export function proposalOptions(
  items: ProposalItem[],
  selection: ProposalSelection,
  normalizeColumnNames = false,
  ambiguousDateOrder: DateOrder | null = null,
): SafeCorrectionOptions {
  const on = (id: ProposalItemId) => items.some((item) => item.id === id) && selection[id];
  const datesItem = items.find((item) => item.id === "dates");
  const dateColumns = on("dates") && datesItem ? resolvedDateColumns(datesItem, ambiguousDateOrder) : [];
  const amount = items.find((item) => item.id === "amount");
  return {
    trimText: on("trim"),
    normalizeSentinels: on("sentinels"),
    normalizeColumnNames,
    removeDuplicates: on("duplicates"),
    imputeMissing: on("impute"),
    ...(on("types") ? { castColumns: typedColumnsOf("types", items, selection) } : {}),
    ...(on("textNumbers") ? { nullifyColumns: typedColumnsOf("textNumbers", items, selection) } : {}),
    ...(dateColumns.length > 0 ? { dateColumns } : {}),
    ...(on("variants") ? { mergeValues: items.find((item) => item.id === "variants")?.merges ?? [] } : {}),
    ...(on("impute") ? { imputeColumns: items.find((item) => item.id === "impute")?.columns?.map((column) => column.name) ?? [] } : {}),
    ...(on("amount") && amount?.lineAmount && unconvertedColumns(amount, selection).length === 0
      ? { lineAmount: amount.lineAmount }
      : {}),
  };
}

function typedColumnsOf(id: "types" | "textNumbers", items: ProposalItem[], selection: ProposalSelection): string[] {
  const item = items.find((candidate) => candidate.id === id);
  return item ? typedColumns(item, selection) : [];
}

/**
 * Why a proposed change is not part of «Aplicar N cambios» although Columnia
 * proposed it: said under the list, so «propone 6» and «Aplicar 4» agree.
 * Changes the person unchecked need no reason, nor does «textNumbers»: its own
 * row says which texts are lost.
 */
export function uncheckedProposalNote(
  items: ProposalItem[],
  selection: ProposalSelection,
  ambiguousOrder: DateOrder | null,
  titleOf: (item: ProposalItem) => string,
): string | null {
  const reasons = items.flatMap((item) => {
    if (item.optIn && !selection[item.id]) {
      return [`«${titleOf(item)}» viene sin marcar porque ${item.optIn}`];
    }
    if (item.id === "amount" && selection.amount && item.lineAmount && unconvertedColumns(item, selection).length > 0) {
      return [`«Añadir «${item.lineAmount.name}»» no cuenta mientras no conviertas ${quoted(unconvertedColumns(item, selection))} a número`];
    }
    if (item.id === "variants" && !item.safe && !selection.variants) {
      return [`«${titleOf(item)}» viene sin marcar porque a veces son valores distintos («papa» y «papá»): mira la lista en «Ver» antes de marcarlo`];
    }
    if (item.id === "impute" && !selection.impute) {
      return [`«${titleOf(item)}» viene sin marcar porque rellenar inventa valores (la mediana o el más frecuente): márcalo solo si te sirve una estimación`];
    }
    if (item.id === "dates" && selection.dates && resolvedDateColumns(item, ambiguousOrder).length === 0) {
      return ["«Convertir a fecha» no cuenta hasta que elijas cómo se leen las fechas"];
    }
    if (item.id === "dates" && !selection.dates && hasAmbiguousDates(item) && ambiguousOrder === null) {
      return ["«Convertir a fecha» viene sin marcar porque sus fechas se pueden leer de dos formas: elige cómo se leen"];
    }
    if (item.id === "types" && selection.types && item.columns && typedColumns(item, selection).length === 0) {
      return ["«Convertir a número» no cuenta mientras no conviertas los marcadores «sin dato»"];
    }
    return [];
  });
  return reasons.length === 0 ? null : `${reasons.join(". ")}.`;
}

export function applyLabel(count: number): string {
  // QA-33: a disabled «Aplicar 0 cambios» read as an action; say what is missing.
  if (count === 0) return "Elige un cambio";
  return count === 1 ? "Aplicar 1 cambio" : `Aplicar ${count} cambios`;
}
