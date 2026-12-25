import type { DatasetProfile } from "../../bridge";
import { formatPercent } from "../../format";
import { plural } from "../../plural";
import { isRowAuditColumn } from "../../rowAudit";

/** Problems worth a word, from the whole dataset; only the ones that are there. */
function problems(profile: DatasetProfile): string[] {
  const columns = profile.columns.filter((column) => !isRowAuditColumn(column.name));
  const count = (read: (column: DatasetProfile["columns"][number]) => number | null | undefined, one: string, many: string) => {
    const affected = columns.filter((column) => (read(column) ?? 0) > 0);
    const total = affected.reduce((sum, column) => sum + (read(column) ?? 0), 0);
    return total === 0 ? [] : [`${plural(total, one, many)} en ${plural(affected.length, "columna", "columnas")}`];
  };
  return [
    ...count((column) => column.nullCount, "nulo", "nulos"),
    ...count((column) => column.sentinelCount, "marcador «sin dato»", "marcadores «sin dato»"),
    ...(profile.duplicateRowCount > 0 ? [plural(profile.duplicateRowCount, "fila duplicada", "filas duplicadas")] : []),
    ...count((column) => column.invalidTypeCount, "valor de otro tipo", "valores de otro tipo"),
    ...count((column) => column.untrimmedCount, "celda con espacios sobrantes", "celdas con espacios sobrantes"),
    ...count((column) => column.encodingIssueCount, "celda con acentos mal leídos", "celdas con acentos mal leídos"),
  ];
}

/**
 * The state of the data in one look: how many cells hold a real value and what
 * is wrong. A «sin dato» marker (N/A, «-») is a gap here, whatever its cell says.
 */
export function QualitySnapshot({ profile }: { profile: DatasetProfile }) {
  const columns = profile.columns.filter((column) => !isRowAuditColumn(column.name));
  const cells = profile.rowCount * columns.length;
  const nulls = columns.reduce((total, column) => total + column.nullCount, 0);
  const markers = columns.reduce((total, column) => total + Math.max(0, column.sentinelCount ?? 0), 0);
  const share = (count: number) => (cells === 0 ? 0 : (count / cells) * 100);
  const filled = cells === 0 ? 100 : Math.min(100, Math.max(0, 100 - share(nulls + markers)));
  const found = problems(profile);

  return (
    <div className="data-health">
      <p className="data-health__figure">
        <strong>{formatPercent(filled, 1)}</strong>
        <span>de las celdas tienen dato{cells > 0 && ` (${plural(cells, "celda", "celdas")})`}</span>
      </p>
      <div className="data-health__bar" aria-hidden="true">
        <span style={{ width: `${filled}%` }} />
        <span className="data-health__markers" style={{ width: `${share(markers)}%` }} />
        <span className="data-health__nulls" style={{ width: `${share(nulls)}%` }} />
      </div>
      {found.length > 0 ? (
        <ul aria-label="Qué falta o hay que revisar">{found.map((problem) => <li key={problem}>{problem}</li>)}</ul>
      ) : (
        <p>Sin huecos, duplicados ni valores fuera de su tipo.</p>
      )}
    </div>
  );
}
