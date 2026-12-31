// What a reusable task brings to Limpiar: the decisions of the proposal, which
// come already marked, and the recipe, one more change to apply.
import type {
  CleaningChange,
  CleaningDecision,
  DatasetColumn,
  SafeCorrectionOptions,
  SavedRecipe,
  TaskCleaning,
  TransformRecipe,
} from "../../bridge";
import { plural } from "../../plural";
import type { firstChanges } from "./proposalModel";

export interface TaskPlan {
  name: string;
  cleaning: TaskCleaning | null;
  /** The recipe still to apply; null once it is in the data. */
  recipe: SavedRecipe | null;
}

/** What goes with the options of «Aplicar»: what a task would repeat of them and the recipe, if it is checked. */
export interface ProposalDecisions {
  cleaning: CleaningDecision;
  /** The changes with their own command, which run first. */
  first?: ReturnType<typeof firstChanges>;
  recipe?: SavedRecipe;
}

/** The decisions behind the options sent to the engine: columns, never the values to replace. */
export function cleaningDecision(options: SafeCorrectionOptions, declined: CleaningChange[]): CleaningDecision {
  const accepted: CleaningDecision["accepted"] = [];
  const accept = (change: CleaningChange, applied: boolean | undefined, columns: string[] = []) => {
    if (applied) accepted.push({ change, columns });
  };
  const listed = (change: CleaningChange, columns: string[] | undefined) => accept(change, (columns?.length ?? 0) > 0, columns);
  accept("sentinels", options.normalizeSentinels);
  accept("trim", options.trimText);
  listed("variants", options.mergeValues?.map((merge) => merge.column));
  listed("types", options.castColumns);
  listed("textNumbers", options.nullifyColumns);
  listed("dates", options.dateColumns?.map((date) => date.column));
  accept("duplicates", options.removeDuplicates);
  accept("impute", options.imputeMissing, options.imputeColumns);
  if (options.lineAmount) accept("amount", true, [options.lineAmount.quantity, options.lineAmount.price]);
  return {
    accepted,
    declined,
    dateOrders: options.dateColumns ?? [],
    normalizeColumnNames: options.normalizeColumnNames,
  };
}

/** «Renombra 2 columnas y filtra filas.»: what the recipe will do, before doing it. */
export function recipeSummary(recipe: TransformRecipe): string {
  const columns = (count: number) => plural(count, "columna", "columnas");
  const parts = [
    recipe.renames.length > 0 && `renombra ${columns(recipe.renames.length)}`,
    recipe.casts.length > 0 && `convierte ${columns(recipe.casts.length)}`,
    recipe.dateParses.length > 0 && `convierte a fecha ${columns(recipe.dateParses.length)}`,
    recipe.contactNormalizations.length > 0 && `normaliza contactos en ${columns(recipe.contactNormalizations.length)}`,
    recipe.findReplace !== null && "reemplaza textos",
    recipe.filters.length > 0 && "quita las filas que no cumplen un filtro",
    recipe.outlierTreatments.length > 0 && `cambia los valores atípicos de ${columns(recipe.outlierTreatments.length)}`,
    recipe.calculatedColumn !== null && `calcula «${recipe.calculatedColumn.name}»`,
    recipe.splitColumn !== null && `divide «${recipe.splitColumn.source}»`,
    recipe.mergeColumns !== null && `combina ${columns(recipe.mergeColumns.sources.length)}`,
    recipe.textExtractions.length > 0 && `extrae ${columns(recipe.textExtractions.length)}`,
    recipe.keepColumns !== null && `deja solo ${columns(recipe.keepColumns.length)}`,
    recipe.groupSummary !== null && `resume las filas por ${recipe.groupSummary.groupBy.join(", ")}`,
  ].filter((part): part is string => typeof part === "string");
  const text = new Intl.ListFormat("es").format(parts) || "no cambia nada";
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}

/** How «Normalizar nombres» of the engine writes a name. */
function normalizedName(name: string): string {
  const plain = name
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}_\s-]/gu, "")
    .replace(/[\s-]+$/u, "")
    .replace(/[\s-]+/gu, "_");
  if (plain === "") return "unnamed";
  return /^\d/.test(plain) ? `col_${plain}` : plain;
}

export function columnsToRename(columns: DatasetColumn[]): number {
  return columns.filter((column) => normalizedName(column.name) !== column.name).length;
}
