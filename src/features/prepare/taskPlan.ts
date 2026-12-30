// What a reusable task brings to Limpiar: the decisions of the proposal, which
// come already marked, and the recipe, one more change to apply.
import type { DatasetColumn, SavedRecipe, TaskCleaning, TransformRecipe } from "../../bridge";
import { plural } from "../../plural";
import { inspectRecipeSchema } from "./recipeSchema";

export interface TaskPlan {
  name: string;
  cleaning: TaskCleaning | null;
  /** The recipe still to apply; null once it is in the data. */
  recipe: SavedRecipe | null;
}

/** What goes with the options of «Aplicar»: what was left unchecked and the recipe, if it is checked. */
export interface ProposalDecisions {
  declined: TaskCleaning["declined"];
  recipe?: SavedRecipe;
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
  if (parts.length === 0) return "No cambia nada.";
  const text = parts.length === 1 ? parts[0]! : `${parts.slice(0, -1).join(", ")} y ${parts.at(-1)}`;
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}

/**
 * Why the recipe does not fit these columns, or null. The types may differ from
 * the ones it was written with: only what its operations need counts.
 */
export function recipeMismatch(recipe: TransformRecipe, dataset: Parameters<typeof inspectRecipeSchema>[1]): string | null {
  const [issue] = inspectRecipeSchema(recipe, dataset);
  if (!issue) return null;
  return issue.kind === "missing"
    ? `falta la columna «${issue.column}»`
    : `la columna «${issue.column}» tiene otro tipo de dato`;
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
