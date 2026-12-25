import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { ColumnProfile, DatasetProfile } from "../../bridge";
import { ROW_AUDIT_COLUMN } from "../../rowAudit";
import { localeText } from "../../test/localeText";
import { QualitySnapshot } from "./QualitySnapshot";

afterEach(cleanup);

const column = (name: string, values: Partial<ColumnProfile> = {}) => ({ name, dataType: "String", nullCount: 0, ...values }) as ColumnProfile;
const profile = (rowCount: number, columns: ColumnProfile[], duplicateRowCount = 0) => ({ rowCount, columns, duplicateRowCount }) as DatasetProfile;

describe("QualitySnapshot", () => {
  it("cuenta como hueco un «N/A» y dice solo los problemas que hay, sin la columna de auditoría", () => {
    render(<QualitySnapshot profile={profile(3040, [
      column("a", { nullCount: 912 }), column("estado", { sentinelCount: 999, untrimmedCount: 1 }),
      ...["c", "d", "e", "f", "g", "h", "i"].map((name) => column(name)),
      column(ROW_AUDIT_COLUMN, { nullCount: 3000 }),
    ], 40)} />);

    // (27.360 - 912 - 999) / 27.360, not the 96,7 % that takes a marker for a value.
    expect(screen.getByText(localeText("93.0%"))).toBeInTheDocument();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    expect(screen.getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "912 nulos en 1 columna",
      "999 marcadores «sin dato» en 1 columna",
      "40 filas duplicadas",
      "1 celda con espacios sobrantes en 1 columna",
    ]);
  });

  it("sin problemas lo dice en una frase, también sin celdas", () => {
    render(<QualitySnapshot profile={profile(0, [])} />);

    expect(screen.getByText(localeText("100.0%"))).toBeInTheDocument();
    expect(screen.queryByText(/celdas\)/)).not.toBeInTheDocument();
    expect(screen.getByText("Sin huecos, duplicados ni valores fuera de su tipo.")).toBeInTheDocument();
  });
});
