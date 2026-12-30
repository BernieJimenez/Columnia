import type { ReusableTask } from "../../bridge";
import { plural } from "../../plural";

type TaskCleaningSource = Pick<ReusableTask, "cleaning" | "recipe">;

/** «4 cambios de la propuesta» and «la receta «Cierre»», the ones there are. */
export function taskCleaningParts({ cleaning, recipe }: TaskCleaningSource): string[] {
  const changes = (cleaning?.accepted.length ?? 0) + (cleaning?.normalizeColumnNames ? 1 : 0);
  return [
    ...(changes > 0 ? [plural(changes, "cambio de la propuesta", "cambios de la propuesta")] : []),
    ...(recipe ? [`la receta «${recipe.name}»`] : []),
  ];
}

export function taskCleaningText(task: TaskCleaningSource): string {
  return taskCleaningParts(task).join(" y ") || "Sin cambios guardados";
}
