import type { DataCheck } from "../bridge";
import { dataCheckText } from "../dataChecks";
import { plural } from "../plural";
import { Icon } from "./Icon";
import "./data-checks.css";

/** What in the data can make a figure mislead, or one line saying nothing does. */
export function DataChecks({ checks, open = false, onFix }: {
  checks: DataCheck[];
  open?: boolean;
  /** «Corregir en Limpiar», where the screen can go there. */
  onFix?: () => void;
}) {
  if (checks.length === 0) {
    return <p className="data-checks data-checks--clear"><Icon name="check" size={16} />Datos revisados: nada raro en lo que se mide.</p>;
  }
  return (
    <details className="data-checks" open={open || undefined}>
      <summary>{plural(checks.length, "aviso sobre los datos", "avisos sobre los datos")}</summary>
      <ul>
        {checks.map((check) => (
          <li key={`${check.kind}:${check.column}:${check.average}`}>
            {/* Its sentence already names both columns. */}
            {check.column !== null && check.kind !== "misplaced" && <strong>{check.column}: </strong>}{dataCheckText(check)}
          </li>
        ))}
      </ul>
      {onFix && <button type="button" className="secondary-action" onClick={onFix}>Corregir en Limpiar</button>}
    </details>
  );
}
