import type { CorrectionSample } from "../../bridge";
import { renderCellValue } from "../../components/CellText";
import { Icon, type IconName } from "../../components/Icon";
import { isBooleanType, isDateType, isDatetimeType, isDecimalType, isNumericType } from "../../dataTypes";
import { decimalText, formatDataType, formatNumber } from "../../format";
import { plural } from "../../plural";

function typeIcon(dataType: string): IconName {
  if (isNumericType(dataType)) return "number";
  if (isDateType(dataType) || isDatetimeType(dataType)) return "calendar";
  return isBooleanType(dataType) ? "boolean" : "text";
}

/**
 * How the data will look with the checked changes: real rows the engine
 * simulated with the chain «Aplicar» runs. A few examples, and it says so.
 */
export function CleanedPreview({ sample: simulated, updating, removed = [], withoutRecipe = false }: {
  /** null while the first simulation runs: the panel keeps its place. */
  sample: CorrectionSample | null;
  /** The table still shows the previous selection. */
  updating: boolean;
  /** Empty columns that will go too. */
  removed?: string[] | undefined;
  /** The recipe of the task will run too and the engine does not simulate it. */
  withoutRecipe?: boolean;
}) {
  const kept = (_: unknown, index: number) => !removed.includes(simulated?.columns[index]?.name ?? "");
  const sample = simulated && removed.length > 0
    ? {
        columns: simulated.columns.filter(kept),
        rows: simulated.rows.map((row) => ({ ...row, before: row.before.filter(kept), after: row.after.filter(kept) })),
      }
    : simulated;
  const changes = sample?.rows.some((row) => row.after.some((value, index) => value !== (row.before[index] ?? null))) ?? false;
  return (
    <section className="cleaned-preview" aria-labelledby="cleaned-preview-title" aria-busy={updating || undefined}>
      <header className="cleaned-preview__head">
        <h3 id="cleaned-preview-title">Así quedarán tus datos</h3>
        <p>
          {sample
            ? <>{changes && <><span className="cleaned-preview__key" aria-hidden="true" />Celdas que cambian · </>}{plural(sample.rows.length, "fila de ejemplo", "filas de ejemplo")}{withoutRecipe && " · sin la receta"}</>
            : "Calculando el resultado…"}
        </p>
      </header>
      {sample && (
        <div className="table-region" role="region" tabIndex={0} aria-label="Ejemplo de tus datos con los cambios marcados">
          <table>
            <thead>
              <tr>
                <th scope="col" className="cell--number">Fila</th>
                {sample.columns.map((column) => {
                  const before = formatDataType(column.beforeType);
                  const after = formatDataType(column.afterType);
                  return (
                    <th key={column.name} scope="col" className={isNumericType(column.afterType) ? "cell--number" : undefined}>
                      <span className="cleaned-preview__column"><Icon name={typeIcon(column.afterType)} size={16} />{column.name}</span>
                      {/* A computed column has no type before. */}
                      <small>{column.beforeType === "" ? <><strong>Nueva</strong> · {after}</> : before === after ? after : <>{before} → <strong>{after}</strong></>}</small>
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {sample.rows.map((row) => (
                <tr key={row.rowNumber}>
                  <th scope="row" className="cell--number">{formatNumber(row.rowNumber)}</th>
                  {row.after.map((value, index) => {
                    const before = row.before[index] ?? null;
                    const column = sample.columns[index];
                    // «4,25» typed as a number reads the same: its header says it is one now.
                    const changed = before !== value && !(before !== null && value !== null
                      && isDecimalType(column?.afterType ?? "") && before === decimalText(value));
                    const earlier = column?.beforeType === "" ? "columna nueva" : `antes: ${before === null ? "nulo" : `«${before}»`}`;
                    return (
                      <td
                        key={column?.name ?? index}
                        className={[changed && "cleaned-preview__changed", column && isNumericType(column.afterType) && "cell--number"].filter(Boolean).join(" ") || undefined}
                        title={changed ? earlier.charAt(0).toUpperCase() + earlier.slice(1) : undefined}
                      >
                        {renderCellValue(value, column?.afterType)}
                        {changed && <span className="visually-hidden"> (cambia; {earlier})</span>}
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
