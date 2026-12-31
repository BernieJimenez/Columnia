import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { localeText } from "../../test/localeText";

import * as bridge from "../../bridge";
import type { DatabaseKind, DatasetPreview, ImportOrigin, QualityRule, RemoteExportPreflight, ReportDesign, SavedRecipe } from "../../bridge";
import { DeliveryPhase, type SavedReport, type SqlDraft } from "./DeliveryPhase";
import {
  INITIAL_DELIVERY_CONTRACT,
  reduceDeliveryContract,
  type DeliveryContractState,
  type DeliveryExportState,
  type DeliveryExportRequest,
} from "./deliveryContract";

beforeEach(() => {
  // The connection form lists the installed drivers of each engine.
  vi.spyOn(bridge, "listDatabaseDrivers").mockImplementation(async (kind) => kind === "sqlserver"
    ? ["ODBC Driver 18 for SQL Server"]
    : kind === "postgresql" ? ["PostgreSQL Unicode(x64)"] : ["MySQL ODBC 9.1 Unicode Driver"]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const dataset: DatasetPreview = {
  fileName: "ventas.csv",
  fileSizeBytes: 2048,
  rowCount: 2,
  columnCount: 4,
  columns: [
    { name: "total", dataType: "Int64" },
    { name: "limite", dataType: "Int64" },
    { name: "estado", dataType: "String" },
    { name: "fecha", dataType: "String" },
  ],
  rows: [["10", "12", "ok", "2024-01-01"], ["20", "20", "ok", "2024-06-01"]],
};

function DeliveryHarness({
  onExport,
  recipeDraft = null,
  preparationChanges = [],
  initialContract = INITIAL_DELIVERY_CONTRACT,
  exportState = { kind: "idle" },
  onCancelExport = () => undefined,
  personalDataColumns = [],
  suggestedRules = [],
  excelLimitIssues = [],
  importOrigin = null,
  rowCount = dataset.rowCount,
  databaseDraft,
}: {
  databaseDraft?: { current: SqlDraft | null };
  rowCount?: number;
  onExport: (request: DeliveryExportRequest) => void;
  recipeDraft?: SavedRecipe | null;
  preparationChanges?: string[];
  initialContract?: DeliveryContractState;
  exportState?: DeliveryExportState;
  onCancelExport?: () => void;
  personalDataColumns?: string[];
  suggestedRules?: QualityRule[];
  excelLimitIssues?: string[];
  importOrigin?: ImportOrigin | null;
}) {
  const [contract, setContract] = useState<DeliveryContractState>(initialContract);
  return (
    <DeliveryPhase
      dataset={{ ...dataset, rowCount }}
      databaseDraft={databaseDraft}
      recipeDraft={recipeDraft}
      preparationChanges={preparationChanges}
      contract={contract}
      exportState={exportState}
      onContractAction={(action) => setContract((current) => reduceDeliveryContract(current, action))}
      onExport={onExport}
      onCancelExport={onCancelExport}
      personalDataColumns={personalDataColumns}
      suggestedRules={suggestedRules}
      excelLimitIssues={excelLimitIssues}
      importOrigin={importOrigin}
    />
  );
}

/** Like DeliveryHarness, and it records every contract the phase produces. */
function RecordingDelivery({
  initial,
  contracts,
  onExport = vi.fn(),
}: {
  initial: DeliveryContractState;
  contracts: DeliveryContractState[];
  onExport?: (request: DeliveryExportRequest) => void;
}) {
  const [contract, setContract] = useState<DeliveryContractState>(initial);
  return (
    <DeliveryPhase
      dataset={dataset}
      contract={contract}
      exportState={{ kind: "idle" }}
      onContractAction={(action) => setContract((current) => {
        const next = reduceDeliveryContract(current, action);
        contracts.push(next);
        return next;
      })}
      onExport={onExport}
      onCancelExport={vi.fn()}
    />
  );
}

function lastRules(contracts: DeliveryContractState[]): QualityRule[] {
  const last = contracts.at(-1);
  return last?.kind === "with_contract" ? last.rules : [];
}

const failingNotNull = {
  passed: false,
  rowCount: 2,
  totalRules: 1,
  failedRules: 1,
  rules: [{
    column: "total",
    kind: "not_null" as const,
    maxInvalid: 0,
    checkedCount: 2,
    invalidCount: 1,
    invalidPct: 50,
    passed: false,
  }],
};
const passingNotNull = {
  ...failingNotNull,
  passed: true,
  failedRules: 0,
  rules: [{ ...failingNotNull.rules[0], invalidCount: 0, invalidPct: 0, passed: true }],
};

const DESTINATION_FOR_FORMAT: Record<string, RegExp> = {
  postgresql: /^Otra base de datos/,
  mysql: /^Otra base de datos/,
  sqlserver: /^SQL Server/,
  sqlserver_script: /^SQL Server/,
  sqlserver_bulk: /^SQL Server/,
};

/** Entregar asks the destination first (2026-10-31), then its format. */
/** Fills the guided connection form (server and, outside Windows sign-in, user) once its driver is known. */
/** The result status region, not the connection form's own persistent one. */
async function fillConnection(server: string, user = "ana", password = "") {
  await screen.findByText(/^Controlador: /);
  fireEvent.change(screen.getByLabelText("Servidor"), { target: { value: server } });
  const userField = screen.queryByLabelText("Usuario");
  if (userField) {
    fireEvent.change(userField, { target: { value: user } });
    fireEvent.change(screen.getByLabelText("Contraseña"), { target: { value: password } });
  }
}

function selectFormat(format: string) {
  fireEvent.click(screen.getByRole("radio", { name: DESTINATION_FOR_FORMAT[format] ?? /^Archivo/ }));
  fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), { target: { value: format } });
}

function choosePowerBi() {
  fireEvent.click(screen.getByRole("radio", { name: /^Power BI/ }));
}


// The export button's blocked reason is an always-mounted role="status"; the state messages are the other one.
function getStateStatus(): HTMLElement {
  // Leaves out the export's blocked reason (AUD-049) and the connection form's own status (AUD-050).
  const [status] = screen.getAllByRole("status").filter((node) => node.id !== "export-blocked-reason" && node.id !== "connection-carry-notice" && !node.closest(".connection-form"));
  if (!status) throw new Error("No hay una región de estado distinta del motivo del bloqueo y del formulario de conexión.");
  return status;
}

/** The folded «Calidad» line, the only part of the block in view until «Cambiar». */
function qualitySummary(): HTMLElement {
  return document.querySelector<HTMLElement>(".delivery-quality > summary")!;
}

describe("compuerta de calidad y editor de reglas (QA-11)", () => {
  it("vuelve a validar al exportar cuando el resultado quedó desactualizado", async () => {
    const validate = vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(passingNotNull);
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} initialContract={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "stale", result: passingNotNull },
    }} />);

    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));

    await waitFor(() => expect(onExport).toHaveBeenCalledOnce());
    expect(validate).toHaveBeenCalledOnce();
  });

  it("descarta la respuesta tardía de una validación si las reglas cambiaron mientras tanto", async () => {
    let resolveValidation!: (result: typeof passingNotNull) => void;
    vi.spyOn(bridge, "validateQualityRules").mockReturnValue(new Promise((resolve) => {
      resolveValidation = resolve;
    }));
    const onExport = vi.fn();
    const contracts: DeliveryContractState[] = [];
    render(<RecordingDelivery onExport={onExport} contracts={contracts} initial={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    }} />);

    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    selectFormat("json");
    await act(async () => resolveValidation(passingNotNull));

    expect(onExport).not.toHaveBeenCalled();
    expect(contracts.at(-1)).toMatchObject({ gate: { kind: "loading" } });
  });

  it("conserva Intro y espacios al teclear listas carácter a carácter", () => {
    const contracts: DeliveryContractState[] = [];
    render(<RecordingDelivery contracts={contracts} initial={{
      kind: "with_contract",
      rules: [{ column: "estado", kind: "allowed_values", maxInvalid: 0, values: [] }],
      gate: { kind: "idle" },
    }} />);
    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));

    const values = screen.getByRole("textbox", { name: "Valores permitidos regla 1" });
    for (const typed of ["a", "a\n", "a\nb"]) {
      fireEvent.change(values, { target: { value: typed } });
    }
    expect(values).toHaveValue("a\nb");
    expect(lastRules(contracts)[0].values).toEqual(["a", "b"]);

    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "schema_contract" },
    });
    const columns = screen.getByRole("textbox", { name: "Columnas requeridas esquema regla 1" });
    fireEvent.change(columns, { target: { value: "" } });
    for (const typed of ["N", "Nombre", "Nombre ", "Nombre c", "Nombre completo"]) {
      fireEvent.change(columns, { target: { value: typed } });
    }
    expect(columns).toHaveValue("Nombre completo");
    expect(lastRules(contracts)[0].columns).toEqual(["Nombre completo"]);
  });

  it("explica a la vista qué falta mientras exportar está deshabilitado", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    const exportButton = screen.getByRole("button", { name: "Exportar CSV" });
    expect(exportButton).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Para exportar, confirma que exportas sin validar.")).toBeVisible();

    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    expect(exportButton).not.toHaveAttribute("aria-disabled", "true");
    expect(screen.queryByText(/^Para exportar,/)).not.toBeInTheDocument();
  });

  it("abre Power BI al terminar «Exportar y abrir en Power BI» con Parquet", async () => {
    const onExport = vi.fn();
    const openInPowerBi = vi.spyOn(bridge, "openLastExportInPowerBi").mockResolvedValue(true);
    const view = render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    choosePowerBi();
    fireEvent.change(screen.getByRole("combobox", { name: "Formato de exportación" }), { target: { value: "parquet" } });
    fireEvent.click(screen.getByRole("button", { name: "Exportar y abrir en Power BI" }));
    await waitFor(() => expect(onExport).toHaveBeenCalledWith(expect.objectContaining({ format: "parquet" })));

    view.rerender(<DeliveryHarness onExport={onExport} exportState={{
      kind: "success",
      result: {
        fileName: "ventas.parquet",
        fileSizeBytes: 2048,
        format: "Parquet",
        protectedColumnCount: 0,
        protectedColumns: [],
        replacedControlCellCount: 0,
      },
    }} />);

    await waitFor(() => expect(openInPowerBi).toHaveBeenCalledOnce());
  });

  it("tras un contrato fallido, editar la regla obliga a validar de nuevo antes de exportar", async () => {
    const validate = vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(failingNotNull);
    const onExport = vi.fn();
    const contracts: DeliveryContractState[] = [];
    render(<RecordingDelivery onExport={onExport} contracts={contracts} initial={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    }} />);

    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Contrato fallido" })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));
    fireEvent.change(screen.getByRole("spinbutton", { name: "Incumplimientos máximos regla 1" }), {
      target: { value: "0" },
    });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna regla 1" }), {
      target: { value: "limite" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));

    await waitFor(() => expect(validate).toHaveBeenCalledTimes(2));
    expect(validate).toHaveBeenLastCalledWith([{ column: "limite", kind: "not_null", maxInvalid: 0 }]);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Contrato fallido" })).toBeInTheDocument());
    expect(onExport).not.toHaveBeenCalled();
  });
});

describe("origen de una importación parcial (AUD-061)", () => {
  const partial: ImportOrigin = {
    table: "dbo.Ventas",
    rowsImported: 100_000,
    partial: true,
    truncatedColumns: ["Notas"],
    replacedColumns: ["Texto"],
  };

  it("dice en el resumen que el dataset es una parte de la tabla y qué columnas se recortaron o sustituyeron", () => {
    render(<DeliveryHarness onExport={vi.fn()} importOrigin={partial} />);
    const summary = screen.getByRole("heading", { name: "Vas a exportar" }).closest("section")!;
    expect(within(summary).getByText("Origen").nextElementSibling)
      .toHaveTextContent(`primeras ${(100_000).toLocaleString("es-ES")} filas de dbo.Ventas`);
    expect(within(summary).getByText("Columnas con textos recortados").nextElementSibling).toHaveTextContent("Notas");
    expect(within(summary).getByText("Columnas con caracteres sustituidos").nextElementSibling).toHaveTextContent("Texto");
  });

  it("sin límite alcanzado no dice «primeras» y sin origen no añade líneas", () => {
    const { unmount } = render(<DeliveryHarness
      onExport={vi.fn()}
      importOrigin={{ ...partial, partial: false, replacedColumns: [] }}
    />);
    const summary = screen.getByRole("heading", { name: "Vas a exportar" }).closest("section")!;
    expect(within(summary).queryByText("Origen")).not.toBeInTheDocument();
    expect(within(summary).getByText("Columnas con textos recortados").nextElementSibling).toHaveTextContent("Notas");
    unmount();

    render(<DeliveryHarness onExport={vi.fn()} />);
    const plain = screen.getByRole("heading", { name: "Vas a exportar" }).closest("section")!;
    expect(within(plain).queryByText("Origen")).not.toBeInTheDocument();
    expect(within(plain).queryByText(/Columnas con/)).not.toBeInTheDocument();
  });
});

describe("límites de Excel (RV19)", () => {
  it("avisa antes de exportar, bloquea Excel y ofrece CSV", () => {
    render(<DeliveryHarness onExport={vi.fn()} excelLimitIssues={["notas: hay celdas de más de 32,767 caracteres, el máximo de Excel."]} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    selectFormat("excel");

    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Este archivo no cabe en Excel.");
    expect(alert).toHaveTextContent("notas: hay celdas de más de 32,767 caracteres");
    expect(screen.getByRole("button", { name: "Exportar Excel" })).toHaveAttribute("aria-disabled", "true");

    fireEvent.click(within(alert).getByRole("button", { name: "Exportar como CSV" }));
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("csv");
    expect(screen.getByRole("button", { name: "Exportar CSV" })).not.toHaveAttribute("aria-disabled", "true");
  });

  it("dice cuántas celdas cambiaron por caracteres de control", () => {
    render(<DeliveryHarness
      onExport={vi.fn()}
      exportState={{
        kind: "success",
        result: {
          fileName: "ventas.xlsx",
          fileSizeBytes: 512,
          format: "Excel",
          protectedColumnCount: 0,
          protectedColumns: [],
          replacedControlCellCount: 3,
        },
      }}
    />);

    expect(screen.getByText("3 celdas tenían caracteres de control que Excel no admite; se cambiaron por «�».")).toBeInTheDocument();
  });
});

describe("comprobaciones propuestas en Entregar", () => {
  const suggestedRules: QualityRule[] = [
    { column: "total", kind: "not_null", maxInvalid: 0 },
    { column: "total", kind: "unique", maxInvalid: 0 },
    { column: "estado", kind: "not_null", maxInvalid: 0 },
  ];

  it("usa las comprobaciones marcadas y valida antes de exportar", () => {
    render(<DeliveryHarness onExport={vi.fn()} suggestedRules={suggestedRules} />);

    const proposal = screen.getByRole("group", { name: "Columnia propone 3 comprobaciones" });
    fireEvent.click(within(proposal).getByRole("checkbox", { name: /estado/ }));
    fireEvent.click(within(proposal).getByRole("button", { name: "Usar estas 2 comprobaciones" }));

    expect(screen.queryByRole("group", { name: /Columnia propone/ })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /^Validar calidad/ })).toBeChecked();
    expect(qualitySummary()).toHaveTextContent("2 reglas se comprobarán");
    expect(screen.getByRole("button", { name: "Validar y exportar CSV" })).not.toHaveAttribute("aria-disabled", "true");
  });

  it("con un contrato incompleto añade solo las sugeridas que faltan (UX-21)", () => {
    render(<DeliveryHarness onExport={vi.fn()} suggestedRules={suggestedRules} />);
    const proposal = screen.getByRole("group", { name: "Columnia propone 3 comprobaciones" });
    fireEvent.click(within(proposal).getByRole("checkbox", { name: /estado/ }));
    fireEvent.click(within(proposal).getByRole("checkbox", { name: /único|unique|repet/i }));
    fireEvent.click(within(proposal).getByRole("button", { name: "Usar esta comprobación" }));
    expect(qualitySummary()).toHaveTextContent("1 regla se comprobará");

    fireEvent.click(screen.getByRole("button", { name: "Añadir las 2 comprobaciones sugeridas que faltan" }));
    expect(qualitySummary()).toHaveTextContent("3 reglas se comprobarán");
    expect(screen.queryByRole("button", { name: /sugeridas que faltan|sugerida que falta/ })).not.toBeInTheDocument();
  });

  it("no da por elegido «Exportar sin validar» mientras propone comprobaciones", () => {
    render(<DeliveryHarness onExport={vi.fn()} suggestedRules={suggestedRules} />);
    expect(screen.getByRole("radio", { name: /^Exportar sin validar/ })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: /^Validar calidad/ })).not.toBeChecked();
    expect(screen.getByRole("group", { name: "Columnia propone 3 comprobaciones" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: /^Exportar sin validar/ }));

    expect(screen.getByRole("radio", { name: /^Exportar sin validar/ })).toBeChecked();
    expect(screen.queryByRole("group", { name: /Columnia propone/ })).not.toBeInTheDocument();
  });

  it("no propone nada cuando ya hay reglas o no hay sugerencias", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    expect(screen.queryByRole("group", { name: /Columnia propone/ })).not.toBeInTheDocument();
  });
});

describe("señales de datos personales en Entregar", () => {
  it("lista las columnas detectadas y exige confirmar una exportación sin protección", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} personalDataColumns={["correo", "cliente"]} />);

    expect(screen.getByText(/Datos personales detectados/)).toBeInTheDocument();
    expect(screen.getByText(/en 2 columnas: correo, cliente\./)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    const exportButton = screen.getByRole("button", { name: "Exportar CSV" });
    expect(exportButton).toHaveAttribute("aria-disabled", "true");

    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que exporto estas columnas sin enmascarar ni aplicar hash" }));
    expect(exportButton).not.toHaveAttribute("aria-disabled", "true");
  });

  it("exporta y abre Power BI al terminar solo cuando se pidió desde su botón", async () => {
    const onExport = vi.fn();
    const openInPowerBi = vi.spyOn(bridge, "openLastExportInPowerBi").mockResolvedValue(false);
    const success: DeliveryExportState = {
      kind: "success",
      result: {
        fileName: "ventas.csv",
        fileSizeBytes: 2048,
        format: "CSV",
        protectedColumnCount: 0,
        protectedColumns: [],
        replacedControlCellCount: 0,
      },
    };
    const view = render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));

    // A plain export never opens Power BI.
    fireEvent.click(screen.getByRole("button", { name: "Exportar CSV" }));
    await waitFor(() => expect(onExport).toHaveBeenCalledTimes(1));
    view.rerender(<DeliveryHarness onExport={onExport} exportState={success} />);
    expect(openInPowerBi).not.toHaveBeenCalled();

    view.rerender(<DeliveryHarness onExport={onExport} exportState={{ kind: "idle" }} />);
    choosePowerBi();
    fireEvent.click(screen.getByRole("button", { name: "Exportar y abrir en Power BI" }));
    await waitFor(() => expect(onExport).toHaveBeenCalledTimes(2));
    expect(onExport).toHaveBeenLastCalledWith(expect.objectContaining({ format: "csv" }));
    view.rerender(<DeliveryHarness onExport={onExport} exportState={{ ...success }} />);
    await waitFor(() => expect(openInPowerBi).toHaveBeenCalledOnce());
    expect(screen.getByText(/Power BI Desktop se abre con esta copia. Para abrirla se guardó a su lado un archivo de conexión .pbids/)).toBeInTheDocument();

    // A cancelled export forgets the request.
    view.rerender(<DeliveryHarness onExport={onExport} exportState={{ kind: "idle" }} />);
    fireEvent.click(screen.getByRole("button", { name: "Exportar y abrir en Power BI" }));
    view.rerender(<DeliveryHarness onExport={onExport} exportState={{ kind: "cancelled" }} />);
    view.rerender(<DeliveryHarness onExport={onExport} exportState={{ ...success }} />);
    expect(openInPowerBi).toHaveBeenCalledOnce();
  });

  it("diseña el informe y lo crea solo con la copia Parquet que lo pidió", async () => {
    const design: ReportDesign = { template: "summary", metric: { kind: "rows" }, date: null, categories: ["estado"], otherMetrics: [], tableColumns: ["estado"], title: null, palette: "green" };
    vi.spyOn(bridge, "getReportPreview").mockResolvedValue({
      design, width: 1280, height: 720, visuals: [], unavailable: null, checks: [], leftOut: [], locale: "es-ES",
      options: { measures: [], metrics: [], dates: [], categories: ["estado"], textDates: [], textNumbers: [], palettes: [] },
    });
    const openCopy = vi.spyOn(bridge, "openLastExportInPowerBi").mockResolvedValue(false);
    const create = vi.spyOn(bridge, "createPowerBiReport").mockResolvedValue({ folderName: "ventas-informe", fileName: "ventas.pbit", opened: true });
    const onExport = vi.fn();
    const phase = (exportState: DeliveryExportState, data = dataset, profiled = true) => (
      <DeliveryPhase
        dataset={data}
        columnProfiles={profiled ? [] : null}
        contract={{ kind: "without_contract", confirmation: "confirmed", gate: { kind: "idle" } } as DeliveryContractState}
        exportState={exportState}
        onContractAction={vi.fn()}
        onExport={onExport}
        onCancelExport={vi.fn()}
      />
    );
    const view = render(phase({ kind: "idle" }, dataset, false));
    expect(screen.queryByRole("button", { name: "Diseñar el informe" })).not.toBeInTheDocument();
    choosePowerBi();
    expect(screen.getByRole("button", { name: "Diseñar el informe" })).toBeDisabled();
    expect(screen.getByText("Se podrá diseñar cuando termine el análisis de calidad.")).toBeInTheDocument();
    view.rerender(phase({ kind: "idle" }));

    // Another format has no report: choosing the design goes back to Parquet.
    const format = screen.getByRole("combobox", { name: "Formato de exportación" });
    fireEvent.change(format, { target: { value: "excel" } });
    const designIt = async () => {
      fireEvent.click(screen.getByRole("button", { name: "Diseñar el informe" }));
      const use = await screen.findByRole("button", { name: "Usar este diseño" });
      await waitFor(() => expect(use).not.toHaveAttribute("aria-disabled"));
      fireEvent.click(use);
    };
    await designIt();
    expect(format).toHaveValue("parquet");
    expect(screen.getByText("Resumen · Número de filas")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Quitar el informe" }));
    expect(screen.getByRole("button", { name: "Exportar y abrir en Power BI" })).toBeInTheDocument();
    await designIt();

    fireEvent.click(screen.getByRole("button", { name: "Exportar y crear el informe" }));
    await waitFor(() => expect(onExport).toHaveBeenCalledWith(expect.objectContaining({ format: "parquet" })));
    const success: DeliveryExportState = {
      kind: "success",
      result: { fileName: "ventas.parquet", fileSizeBytes: 2048, format: "Parquet", protectedColumnCount: 0, protectedColumns: [], replacedControlCellCount: 0 },
    };
    view.rerender(phase(success));
    expect(await screen.findByText("Informe creado")).toBeInTheDocument();
    expect(create).toHaveBeenCalledExactlyOnceWith(design);
    expect(openCopy).not.toHaveBeenCalled();

    // Other data: the engine says whether the design still fits them.
    view.rerender(phase(success, { ...dataset }));
    expect(screen.getByText("Comprobando tu informe con estos datos…")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Cambiar el diseño" })).toBeInTheDocument();
  });

  it("usa el informe de una tarea si encaja con los datos, y lo dice si no", async () => {
    const design: ReportDesign = { template: "summary", metric: { kind: "sum", column: "total" }, date: "fecha", categories: ["estado"], otherMetrics: [], tableColumns: ["estado"], title: "Ventas del mes", palette: "blue" };
    const fresh = { ...design, tableColumns: ["estado", "nueva"], title: null, palette: "green" as const };
    let answer!: (preview: bridge.ReportPreview) => void;
    const ask = vi.spyOn(bridge, "getReportPreview").mockReturnValueOnce(new Promise((resolve) => { answer = resolve; }));
    const onSavedReportChange = vi.fn();
    const onExport = vi.fn();
    const phase = (savedReport: SavedReport) => (
      <DeliveryPhase
        dataset={dataset}
        columnProfiles={[]}
        contract={{ kind: "without_contract", confirmation: "confirmed", gate: { kind: "idle" } } as DeliveryContractState}
        exportState={{ kind: "idle" }}
        exportFormat="parquet"
        savedReport={savedReport}
        onSavedReportChange={onSavedReportChange}
        onContractAction={vi.fn()}
        onExport={onExport}
        onCancelExport={vi.fn()}
      />
    );
    const view = render(phase({ design, dataset: null }));
    expect(screen.getByRole("radio", { name: "Power BI" })).toBeChecked();
    // Exporting now would leave the report out without saying it.
    const button = screen.getByRole("button", { name: "Exportar y abrir en Power BI" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Para exportar, espera a que se compruebe tu informe.")).toBeInTheDocument();
    expect(ask).toHaveBeenCalledExactlyOnceWith({ template: "summary", metric: design.metric, date: "fecha", categories: ["estado"] });
    await act(async () => answer({ design: fresh, unavailable: null } as bridge.ReportPreview));
    const checked = { dataset, design: { ...fresh, title: "Ventas del mes", palette: "blue" } };
    expect(onSavedReportChange).toHaveBeenCalledExactlyOnceWith(checked);
    view.rerender(phase(checked as SavedReport));
    expect(screen.getByRole("button", { name: "Exportar y crear el informe" })).not.toHaveAttribute("aria-disabled");

    cleanup();
    ask.mockRejectedValueOnce(new Error("La columna 'total' no se puede usar en este gráfico."));
    render(phase({ design, dataset: null }));
    expect(await screen.findByText(/Tu informe guardado no encaja con estos datos: La columna 'total'/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Exportar y abrir en Power BI" })).not.toHaveAttribute("aria-disabled");
  });

  it("abre el diseñador con lo que enseñaba Gráficos, una sola vez", async () => {
    const preview = vi.spyOn(bridge, "getReportPreview").mockReturnValue(new Promise(() => {}));
    const onReportSeedUsed = vi.fn();
    const onExportFormatChange = vi.fn();
    const seed = { metric: { kind: "sum", column: "total" } as const, date: "fecha", categories: ["ciudad"] };
    const phase = (reportSeed: typeof seed | null) => (
      <DeliveryPhase
        dataset={dataset}
        columnProfiles={[]}
        contract={{ kind: "without_contract", confirmation: "confirmed", gate: { kind: "idle" } } as DeliveryContractState}
        exportState={{ kind: "idle" }}
        reportSeed={reportSeed}
        onReportSeedUsed={onReportSeedUsed}
        onExportFormatChange={onExportFormatChange}
        onContractAction={vi.fn()}
        onExport={vi.fn()}
        onCancelExport={vi.fn()}
      />
    );
    const view = render(phase(seed));
    expect(await screen.findByRole("dialog", { name: "Diseñar el informe" })).toBeInTheDocument();
    expect(preview).toHaveBeenCalledExactlyOnceWith({ ...seed, template: "summary" });
    expect(onReportSeedUsed).toHaveBeenCalledOnce();
    expect(onExportFormatChange).toHaveBeenLastCalledWith("parquet");
    view.rerender(phase(null));
    fireEvent.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Power BI" })).toBeChecked();
  });

  it("Power BI es un destino propio con CSV, Excel y Parquet", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    // A file export never opens Power BI.
    expect(screen.queryByRole("button", { name: "Exportar y abrir en Power BI" })).not.toBeInTheDocument();
    selectFormat("json");
    choosePowerBi();
    const formats = screen.getByRole("combobox", { name: "Formato de exportación" });
    expect([...formats.querySelectorAll("option")].map((option) => option.value)).toEqual(["parquet", "csv", "excel"]);
    // JSON is not something Power BI opens: the destination proposes Parquet.
    expect(formats).toHaveValue("parquet");
    expect(screen.getByRole("button", { name: "Exportar y abrir en Power BI" })).toBeInTheDocument();
  });

  it("organiza Entregar por destinos y explica cada formato", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    expect(screen.getByRole("radio", { name: /^Archivo/ })).toBeChecked();
    fireEvent.click(screen.getByRole("radio", { name: /^SQL Server/ }));
    const formats = screen.getByRole("combobox", { name: "Formato de exportación" });
    expect([...formats.querySelectorAll("option")].map((option) => option.value)).toEqual(["sqlserver_script", "sqlserver", "sqlserver_bulk"]);
    expect(formats).toHaveValue("sqlserver_script");
    expect(screen.getByText(/Columnia no necesita conectarse al servidor/)).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Tabla" })).toHaveAttribute("placeholder", "Nombre del archivo");
    expect(screen.getByRole("button", { name: "Exportar script T-SQL" })).toBeInTheDocument();
    selectFormat("sqlserver_bulk");
    expect(screen.getByRole("button", { name: "Exportar paquete BULK INSERT" })).toBeInTheDocument();
    // The direct connection asks for the server, not for an ODBC string.
    selectFormat("sqlserver");
    expect(screen.getByLabelText("Servidor")).toBeInTheDocument();
    expect(screen.queryByLabelText("Cadena de conexión ODBC")).not.toBeInTheDocument();
    expect(screen.getByText("Conexión · SQL Server")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Exportar a SQL Server$/ })).toBeInTheDocument();
  });

  it("el script de SQL Server puede añadir filas o actualizar por clave en una tabla elegida", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    selectFormat("sqlserver_script");

    const target = screen.getByRole("group", { name: "Tabla en SQL Server" });
    expect(within(target).getByRole("radio", { name: /^Crear una tabla nueva/ })).toBeChecked();
    expect(within(target).getByRole("combobox", { name: "Largo de las columnas de texto" })).toHaveValue("fitted");
    fireEvent.change(within(target).getByRole("textbox", { name: "Esquema" }), { target: { value: "ventas" } });
    fireEvent.change(within(target).getByRole("textbox", { name: "Tabla" }), { target: { value: "Pedidos" } });

    fireEvent.click(within(target).getByRole("radio", { name: /^Actualizar por clave/ }));
    expect(within(target).queryByRole("combobox", { name: "Largo de las columnas de texto" })).not.toBeInTheDocument();
    const button = screen.getByRole("button", { name: "Exportar script T-SQL" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/elige al menos una columna clave/)).toBeInTheDocument();

    fireEvent.click(within(target).getByRole("checkbox", { name: "estado" }));
    fireEvent.click(within(target).getByRole("checkbox", { name: "total" }));
    expect(button).not.toHaveAttribute("aria-disabled", "true");
    fireEvent.click(button);
    expect(onExport).toHaveBeenCalledWith(expect.objectContaining({
      format: "sqlserver_script",
      // Keys keep the dataset's column order.
      sqlServerScript: { schema: "ventas", table: "Pedidos", mode: "upsert", keyColumns: ["total", "estado"], textSize: "fitted" },
    }));

    fireEvent.click(within(target).getByRole("radio", { name: /^Añadir filas/ }));
    fireEvent.click(button);
    expect(onExport).toHaveBeenLastCalledWith(expect.objectContaining({
      sqlServerScript: expect.objectContaining({ mode: "append", keyColumns: [] }),
    }));
  });

  it("deja el botón bloqueado en el orden de tabulación y describe el motivo en una región de estado siempre montada", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    selectFormat("sqlserver_script");

    const status = document.getElementById("export-blocked-reason")!;
    expect(status).toHaveAttribute("role", "status");
    expect(status).toBeEmptyDOMElement();

    const target = screen.getByRole("group", { name: "Tabla en SQL Server" });
    fireEvent.click(within(target).getByRole("radio", { name: /^Actualizar por clave/ }));
    // The same node changes its text; it is not mounted with it.
    expect(document.getElementById("export-blocked-reason")).toBe(status);
    expect(status).toHaveTextContent(/elige al menos una columna clave/);

    const button = screen.getByRole("button", { name: "Exportar script T-SQL" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).not.toBeDisabled();
    expect(button).toHaveAttribute("aria-describedby", "export-blocked-reason");
    expect(button).toHaveAccessibleDescription(/elige al menos una columna clave/);
    fireEvent.click(button);
    expect(onExport).not.toHaveBeenCalled();

    fireEvent.click(within(target).getByRole("checkbox", { name: "estado" }));
    expect(document.getElementById("export-blocked-reason")).toBe(status);
    expect(status).toBeEmptyDOMElement();
    expect(button).not.toHaveAttribute("aria-disabled", "true");
  });

  it("avisa antes del botón de que el script T-SQL será demasiado grande y propone el paquete BULK INSERT", () => {
    render(<DeliveryHarness onExport={vi.fn()} rowCount={3_000_000} />);
    selectFormat("sqlserver_script");
    const notice = screen.getByText(/Este script será muy grande/).closest<HTMLElement>("[role='status']")!;
    expect(notice).toHaveTextContent(/Este script será muy grande para SQL Server \(unos [\d.]+ MB\)/);
    expect(notice).toHaveTextContent("Usa el paquete BULK INSERT.");
    // It does not block the export.
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    expect(screen.getByRole("button", { name: "Exportar script T-SQL" })).not.toHaveAttribute("aria-disabled", "true");

    fireEvent.click(within(notice).getByRole("button", { name: "Cambiar a Paquete BULK INSERT" }));
    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("sqlserver_bulk");
    expect(screen.queryByText(/Este script será muy grande/)).not.toBeInTheDocument();
  });

  it("no avisa del tamaño del script T-SQL con pocas filas", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    selectFormat("sqlserver_script");
    expect(screen.queryByText(/Este script será muy grande/)).not.toBeInTheDocument();
  });

  it("no pide confirmación cuando se elige una protección", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} personalDataColumns={["correo"]} />);

    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Protección de datos personales" }), { target: { value: "mask" } });

    expect(screen.queryByRole("checkbox", { name: /sin enmascarar ni aplicar hash/ })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Exportar CSV" }));
    expect(onExport).toHaveBeenCalledWith(expect.objectContaining({ privacyMode: "mask" }));
  });
});

const recipeDraft: SavedRecipe = {
  version: 1,
  name: "Receta de prueba",
  savedAt: "2026-08-26T00:00:00Z",
  recipe: {
    renames: [],
    casts: [],
    dateParses: [],
    filters: [],
    calculatedColumn: null,
    findReplace: null,
    keepColumns: null,
    splitColumn: null,
    mergeColumns: null,
    outlierTreatments: [],
    groupSummary: null,
    contactNormalizations: [],
    textExtractions: [],
  },
};

function preflightResult(kind: DatabaseKind, ready = true): RemoteExportPreflight {
  return {
    kind,
    schema: "public",
    table: "dataset",
    tablePolicy: "create_only",
    tableExists: false,
    ready,
    issues: ready ? [] : [{
      severity: "blocking",
      category: "policy",
      column: null,
      message: "La tabla ya existe y la política Crear requiere una tabla nueva.",
    }],
  };
}

describe("DeliveryPhase", () => {
  it("exige confirmación explícita antes de exportar sin contrato", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    selectFormat("parquet");
    const exportButton = screen.getByRole("button", { name: "Exportar Parquet" });
    expect(exportButton).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    expect(exportButton).not.toHaveAttribute("aria-disabled", "true");
    fireEvent.click(exportButton);

    expect(onExport).toHaveBeenCalledWith({
      format: "parquet",
      privacyMode: "none",
      validation: { kind: "explicitly_unvalidated" },
    });
  });

  it("valida y exporta desde una acción cuando el contrato aprueba", async () => {
    const validate = vi.spyOn(bridge, "validateQualityRules").mockResolvedValue({
      passed: true,
      rowCount: 2,
      totalRules: 1,
      failedRules: 0,
      rules: [{
        column: "total",
        kind: "not_null",
        maxInvalid: 0,
        checkedCount: 2,
        invalidCount: 0,
        invalidPct: 0,
        passed: true,
      }],
    });
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    const exportButton = screen.getByRole("button", { name: "Validar y exportar CSV" });
    expect(exportButton).not.toHaveAttribute("aria-disabled", "true");
    expect(screen.queryByRole("button", { name: "Validar contrato" })).not.toBeInTheDocument();
    fireEvent.click(exportButton);

    await waitFor(() =>
      expect(getStateStatus()).toHaveTextContent("Contrato aprobado"),
    );
    expect(validate).toHaveBeenCalledOnce();
    expect(onExport).toHaveBeenCalledWith({
      format: "csv",
      privacyMode: "none",
      validation: {
        kind: "contract",
        rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      },
    });
    expect(onExport).toHaveBeenCalledOnce();
  });

  it("no duplica la validación si la acción principal recibe dos clics síncronos", async () => {
    let resolveValidation!: (result: Awaited<ReturnType<typeof bridge.validateQualityRules>>) => void;
    const validationPromise = new Promise<Awaited<ReturnType<typeof bridge.validateQualityRules>>>((resolve) => {
      resolveValidation = resolve;
    });
    const validate = vi.spyOn(bridge, "validateQualityRules").mockReturnValue(validationPromise);
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    const exportButton = screen.getByRole("button", { name: "Validar y exportar CSV" });
    act(() => {
      fireEvent.click(exportButton);
      fireEvent.click(exportButton);
    });

    expect(validate).toHaveBeenCalledOnce();
    resolveValidation({
      passed: true,
      rowCount: 2,
      totalRules: 1,
      failedRules: 0,
      rules: [{
        column: "total",
        kind: "not_null",
        maxInvalid: 0,
        checkedCount: 2,
        invalidCount: 0,
        invalidPct: 0,
        passed: true,
      }],
    });
    await waitFor(() => expect(onExport).toHaveBeenCalledOnce());
  });

  it("no exporta si falla la validación iniciada desde la acción principal", async () => {
    const validate = vi.spyOn(bridge, "validateQualityRules").mockResolvedValue({
      passed: false,
      rowCount: 2,
      totalRules: 1,
      failedRules: 1,
      rules: [{
        column: "total",
        kind: "not_null",
        maxInvalid: 0,
        checkedCount: 2,
        invalidCount: 1,
        invalidPct: 50,
        passed: false,
      }],
    });
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));

    await waitFor(() => expect(screen.getByRole("heading", { name: "Contrato fallido" })).toBeInTheDocument());
    expect(screen.getByText("Valores nulos · total")).toBeInTheDocument();
    expect(validate).toHaveBeenCalledOnce();
    expect(onExport).not.toHaveBeenCalled();
  });

  it("exporta directamente cuando el gate vigente ya está aprobado", () => {
    const validate = vi.spyOn(bridge, "validateQualityRules");
    const onExport = vi.fn();
    const passedContract: DeliveryContractState = {
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: {
        kind: "ready",
        result: {
          passed: true,
          rowCount: 2,
          totalRules: 1,
          failedRules: 0,
          rules: [{
            column: "total",
            kind: "not_null",
            maxInvalid: 0,
            checkedCount: 2,
            invalidCount: 0,
            invalidPct: 0,
            passed: true,
          }],
        },
      },
    };
    render(<DeliveryHarness onExport={onExport} initialContract={passedContract} />);

    fireEvent.click(screen.getByRole("button", { name: "Exportar CSV" }));

    expect(validate).not.toHaveBeenCalled();
    expect(onExport).toHaveBeenCalledOnce();
    expect(onExport).toHaveBeenCalledWith({
      format: "csv",
      privacyMode: "none",
      validation: {
        kind: "contract",
        rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      },
    });
  });

  it("resume las reglas guardadas y mantiene el constructor fuera del recorrido habitual", () => {
    const initialContract: DeliveryContractState = {
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    };
    render(<DeliveryHarness onExport={vi.fn()} initialContract={initialContract} />);

    expect(screen.getByRole("heading", { name: "Qué se exige" })).toBeInTheDocument();
    expect(screen.getByText("total: no admite valores nulos · no se permiten incumplimientos.")).toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Comprobación regla 1" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Validar y exportar CSV" })).not.toHaveAttribute("aria-disabled", "true");

    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));
    expect(screen.getByRole("combobox", { name: "Comprobación regla 1" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cerrar edición" })).toHaveAttribute("aria-expanded", "true");
  });

  it("incluye la calidad aprobada en el resultado publicado", () => {
    const approvedContract: DeliveryContractState = {
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: {
        kind: "ready",
        result: {
          passed: true,
          rowCount: 2,
          totalRules: 1,
          failedRules: 0,
          rules: [{
            column: "total",
            kind: "not_null",
            maxInvalid: 0,
            checkedCount: 2,
            invalidCount: 0,
            invalidPct: 0,
            passed: true,
          }],
        },
      },
    };
    render(<DeliveryHarness
      onExport={vi.fn()}
      initialContract={approvedContract}
      exportState={{
        kind: "success",
        result: {
          fileName: "ventas.csv",
          fileSizeBytes: 512,
          format: "CSV",
          protectedColumnCount: 0,
          protectedColumns: [],
          replacedControlCellCount: 0,
        },
      }}
    />);

    const result = screen.getByRole("region", { name: "Copia lista" });
    expect(within(result).getByText("1 regla aprobada sobre 2 filas")).toBeInTheDocument();
    expect(within(result).queryByText("Esta copia no incluye una validación de calidad.")).not.toBeInTheDocument();
  });

  it("ofrece exportación JSON con la misma compuerta de calidad", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("json");
    fireEvent.click(screen.getByRole("button", { name: "Exportar JSON" }));

    expect(onExport).toHaveBeenCalledWith({
      format: "json",
      privacyMode: "none",
      validation: { kind: "explicitly_unvalidated" },
    });
  });

  it("ofrece exportación SQL con la misma compuerta de calidad", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("sql");
    fireEvent.click(screen.getByRole("button", { name: "Exportar SQL" }));

    expect(onExport).toHaveBeenCalledWith({
      format: "sql",
      privacyMode: "none",
      validation: { kind: "explicitly_unvalidated" },
    });
  });

  it("ofrece destinos Excel y SQLite con la compuerta de calidad", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    const format = screen.getByRole("combobox", { name: "Formato de exportación" });
    fireEvent.change(format, { target: { value: "excel" } });
    fireEvent.click(screen.getByRole("button", { name: "Exportar Excel" }));
    fireEvent.change(format, { target: { value: "sqlite" } });
    fireEvent.click(screen.getByRole("button", { name: "Exportar SQLite" }));

    expect(onExport).toHaveBeenNthCalledWith(1, {
      format: "excel",
      privacyMode: "none",
      validation: { kind: "explicitly_unvalidated" },
    });
    expect(onExport).toHaveBeenNthCalledWith(2, {
      format: "sqlite",
      privacyMode: "none",
      validation: { kind: "explicitly_unvalidated" },
    });
  });

  it("explica que el bundle incluirá la receta validada de la sesión", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} recipeDraft={recipeDraft} />);

    selectFormat("bundle");

    expect(screen.getByRole("note")).toHaveTextContent("recipe.json");
    expect(screen.getByRole("note")).toHaveTextContent("manifest.json");
    expect(screen.getByRole("note")).toHaveTextContent("delivery-summary.md");
  });

  it("no promete una receta que el paquete no lleva (TXT-07)", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    const format = screen.getByRole("combobox", { name: "Formato de exportación" });
    expect(screen.getByRole("option", { name: /Paquete Columnia/ })).not.toHaveTextContent("receta");

    fireEvent.change(format, { target: { value: "bundle" } });

    const note = screen.getByRole("note");
    expect(note).toHaveTextContent("dataset.csv, dictionary.json, delivery-summary.md y manifest.json");
    expect(note).toHaveTextContent("No lleva recipe.json porque no hay una receta activa");
  });

  it("permite seleccionar una política de privacidad antes de exportar", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);
    const privacyControl = screen.getByRole("combobox", { name: "Protección de datos personales" });
    // The hash caveat only appears when hashing is chosen.
    expect(screen.queryByText(/Es seudonimización, no anonimización/)).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    fireEvent.change(privacyControl, {
      target: { value: "hash" },
    });
    expect(privacyControl).toHaveAttribute("aria-describedby", "privacy-mode-note");
    expect(screen.getByText(/Es seudonimización, no anonimización/)).toBeInTheDocument();
    selectFormat("excel");
    fireEvent.click(screen.getByRole("button", { name: "Exportar Excel" }));

    expect(onExport).toHaveBeenCalledWith({
      format: "excel",
      privacyMode: "hash",
      validation: { kind: "explicitly_unvalidated" },
    });
  });

  it("analiza política y esquema antes de habilitar una tabla remota", async () => {
    const onExport = vi.fn();
    const preflight = vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue(preflightResult("postgresql"));
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("postgresql");
    const exportButton = screen.getByRole("button", { name: "Exportar a PostgreSQL" });
    expect(exportButton).toHaveAttribute("aria-disabled", "true");
    await fillConnection("localhost", "ana", "secret");
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));

    await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));
    expect(preflight).toHaveBeenCalledWith(expect.objectContaining({
      kind: "postgresql",
      connection: {
        driver: "PostgreSQL Unicode(x64)",
        server: "localhost",
        port: "",
        database: "",
        authentication: "password",
        user: "ana",
        password: "secret",
        trustServerCertificate: false,
        allowUnencrypted: false,
      },
      // PostgreSQL starts in «public», with the table named after the file.
      schema: "public",
      table: "ventas",
      tablePolicy: "create_only",
    }), "none");
    // The summary says where the rows go, without the password.
    const summary = screen.getByRole("region", { name: "Vas a exportar" });
    expect(within(summary).getByText("Servidor").nextElementSibling).toHaveTextContent("localhost");
    expect(within(summary).getByText("Base de datos").nextElementSibling).toHaveTextContent("la predeterminada del usuario");
    expect(within(summary).getByText("Autenticación").nextElementSibling).toHaveTextContent("usuario ana con contraseña");
    expect(summary).not.toHaveTextContent("secret");
    expect(exportButton).not.toHaveAttribute("aria-disabled", "true");
    fireEvent.click(exportButton);
    expect(onExport).toHaveBeenCalledWith(expect.objectContaining({
      format: "postgresql",
      databaseTarget: expect.objectContaining({ tablePolicy: "create_only" }),
      validation: { kind: "explicitly_unvalidated" },
    }));
  });

  it("descarta la conexión al pasar a un formato de archivo y volver al mismo motor", async () => {
    const preflight = vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue(preflightResult("postgresql"));
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("postgresql");
    await fillConnection("localhost", "ana", "secret");
    expect(screen.getByRole("button", { name: "Analizar compatibilidad" })).toBeEnabled();

    selectFormat("csv");
    selectFormat("postgresql");

    await screen.findByText(/^Controlador: /);
    expect(screen.getByLabelText("Servidor")).toHaveValue("");
    const analyze = screen.getByRole("button", { name: "Analizar compatibilidad" });
    expect(analyze).toHaveAttribute("aria-disabled", "true");
    // An untouched form shows no error: it appears once the person tries to use the connection.
    expect(screen.queryByText("Completa la conexión con el servidor.")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Servidor")).not.toHaveAttribute("aria-invalid");
    fireEvent.click(analyze);
    expect(screen.getByRole("alert")).toHaveTextContent("Completa la conexión con el servidor.");
    expect(screen.getByLabelText("Servidor")).toHaveAttribute("aria-invalid", "true");
    expect(preflight).not.toHaveBeenCalled();
  });

  it("al volver a Entregar siguen la tabla y las claves escritas, sin la conexión", () => {
    const databaseDraft: { current: SqlDraft | null } = { current: null };
    const visit = () => render(<DeliveryHarness onExport={vi.fn()} databaseDraft={databaseDraft} />);
    const first = visit();
    selectFormat("sqlserver");
    fireEvent.change(screen.getByLabelText("Tabla"), { target: { value: "ventas_mes" } });
    first.unmount();
    expect(databaseDraft.current).toMatchObject({ fileName: "ventas.csv", target: { table: "ventas_mes", connection: null } });
    const second = visit();
    selectFormat("sqlserver");
    expect(screen.getByLabelText("Tabla")).toHaveValue("ventas_mes");
    second.unmount();
    // Another file starts with its own name.
    if (databaseDraft.current) databaseDraft.current.fileName = "otro.csv";
    visit();
    selectFormat("sqlserver");
    expect(screen.getByLabelText("Tabla")).toHaveValue("ventas");
  });

  it("propone el esquema de cada motor y una tabla con el nombre del archivo", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    selectFormat("sqlserver");
    expect(screen.getByLabelText("Esquema de destino")).toHaveValue("dbo");
    expect(screen.getByLabelText("Tabla")).toHaveValue("ventas");
    selectFormat("postgresql");
    expect(screen.getByLabelText("Esquema de destino")).toHaveValue("public");
    selectFormat("mysql");
    expect(screen.getByLabelText("Esquema de destino")).toHaveValue("");
    // A schema the person typed is kept when the engine changes.
    fireEvent.change(screen.getByLabelText("Esquema de destino"), { target: { value: "ventas" } });
    selectFormat("postgresql");
    expect(screen.getByLabelText("Esquema de destino")).toHaveValue("ventas");
  });

  it("Reemplazar avisa del borrado, pide su propia confirmación y nombra la tabla y el servidor en el botón", async () => {
    const onExport = vi.fn();
    vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue({
      ...preflightResult("postgresql"), table: "ventas", tablePolicy: "replace", tableExists: true,
    });
    render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    selectFormat("postgresql");
    await fillConnection("db.local", "ana", "secret");
    fireEvent.click(screen.getByRole("radio", { name: /^Reemplazar la tabla/ }));
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));

    expect(screen.getByText("La tabla public.ventas ya existe: se borrarán sus filas y se volverá a crear con estos datos.")).toBeInTheDocument();
    const button = screen.getByRole("button", { name: "Reemplazar public.ventas en db.local" });
    // A destructive write is not the green primary of a safe export; server and table stay whole.
    expect(button).toHaveClass("danger-action");
    expect(button).not.toHaveClass("primary-action");
    expect([...button.querySelectorAll(".export-action__name")].map((node) => node.textContent))
      .toEqual(["public.ventas", "db.local"]);
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText(/^Para exportar, confirma que se borrará el contenido actual de la tabla\.$/)).toBeInTheDocument();
    fireEvent.click(button);
    expect(onExport).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("checkbox", { name: "Entiendo que se borrará el contenido actual de public.ventas" }));
    expect(button).not.toHaveAttribute("aria-disabled", "true");
    fireEvent.click(button);
    expect(onExport).toHaveBeenCalledWith(expect.objectContaining({
      databaseTarget: expect.objectContaining({ tablePolicy: "replace", table: "ventas" }),
    }));
  });

  describe("tras escribir en una base de datos", () => {
    function WritingHarness({ onExport }: { onExport: (request: DeliveryExportRequest) => void }) {
      const [exportState, setExportState] = useState<DeliveryExportState>({ kind: "idle" });
      return (
        <DeliveryPhase
          dataset={dataset}
          contract={{ kind: "without_contract", confirmation: "confirmed", gate: { kind: "idle" } }}
          exportState={exportState}
          onContractAction={() => undefined}
          onExport={(request) => {
            onExport(request);
            setExportState({
              kind: "success",
              result: {
                fileName: "ventas", fileSizeBytes: 0, format: "PostgreSQL", rowCount: 2,
                protectedColumnCount: 0, protectedColumns: [], replacedControlCellCount: 0,
              },
            });
          }}
          onCancelExport={vi.fn()}
        />
      );
    }

    async function analyseWith(policy: "replace" | "append", tableExists: boolean, existingRowCount?: number) {
      const onExport = vi.fn();
      const preflight = vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue({
        ...preflightResult("postgresql"),
        table: "ventas",
        tablePolicy: policy,
        tableExists,
        existingRowCount,
      });
      render(<WritingHarness onExport={onExport} />);
      selectFormat("postgresql");
      await fillConnection("db.local", "ana", "secret");
      fireEvent.click(screen.getByRole("radio", { name: policy === "replace" ? /^Reemplazar la tabla/ : /^Añadir filas/ }));
      fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
      await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));
      return { onExport, preflight };
    }

    it("Reemplazar: el botón queda bloqueado, la casilla desmarcada y hace falta analizar y confirmar de nuevo", async () => {
      const { onExport, preflight } = await analyseWith("replace", true, 1_200);
      expect(screen.getByText(/se borrarán sus 1.?200 filas/)).toBeInTheDocument();
      const confirmName = "Entiendo que se borrará el contenido actual de public.ventas";
      fireEvent.click(screen.getByRole("checkbox", { name: confirmName }));
      const button = screen.getByRole("button", { name: "Reemplazar public.ventas en db.local" });
      fireEvent.click(button);
      expect(onExport).toHaveBeenCalledOnce();

      // The result says what happened to the table, and the button does not become «Exportar otra copia».
      expect(screen.getByRole("heading", { name: "Tabla escrita" })).toHaveAccessibleDescription(/Se reemplazó la tabla anterior\. Se borraron las 1.?200 filas anteriores\.$/);
      expect(screen.queryByRole("button", { name: "Exportar otra copia" })).not.toBeInTheDocument();
      await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "true"));
      const box = screen.getByRole("checkbox", { name: /Entiendo que se borrará el contenido actual de public\.ventas/ });
      expect(box).not.toBeChecked();
      expect(box).toBeDisabled();
      // The reason is not the list of three requirements: the table was just written.
      expect(document.getElementById("export-blocked-reason"))
        .toHaveTextContent("Ya se escribió la tabla. Para escribir de nuevo, vuelve a analizar la compatibilidad.");
      // Neither warning (analysed nor conditional) is repeated while the result is shown.
      expect(screen.queryByText(/ya existe: se borrarán/)).not.toBeInTheDocument();
      expect(screen.queryByText(/ya existe, se borrarán/)).not.toBeInTheDocument();
      expect(screen.getByText(/el análisis anterior no sirve/)).toBeInTheDocument();      fireEvent.click(button);
      expect(onExport).toHaveBeenCalledOnce();

      fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
      await waitFor(() => expect(preflight).toHaveBeenCalledTimes(2));
      await waitFor(() => expect(screen.getByRole("checkbox", { name: confirmName })).toBeEnabled());
      expect(button).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(screen.getByRole("checkbox", { name: confirmName }));
      expect(button).not.toHaveAttribute("aria-disabled", "true");
    });

    it("Añadir: tras escribir también hay que analizar de nuevo, y el resultado cuenta las filas añadidas", async () => {
      const { onExport } = await analyseWith("append", true);
      const button = screen.getByRole("button", { name: "Exportar a PostgreSQL" });
      fireEvent.click(button);
      expect(onExport).toHaveBeenCalledOnce();
      expect(screen.getByRole("heading", { name: "Tabla escrita" })).toHaveAccessibleDescription(/Se añadieron 2 filas a la tabla existente\.$/);
      await waitFor(() => expect(button).toHaveAttribute("aria-disabled", "true"));
      expect(document.getElementById("export-blocked-reason")).toHaveTextContent("vuelve a analizar la compatibilidad");
    });

    it("Reemplazar con una tabla vacía o de recuento desconocido no inventa cuántas filas se borraron", async () => {
      await analyseWith("replace", true);
      fireEvent.click(screen.getByRole("checkbox", { name: "Entiendo que se borrará el contenido actual de public.ventas" }));
      fireEvent.click(screen.getByRole("button", { name: "Reemplazar public.ventas en db.local" }));
      const heading = screen.getByRole("heading", { name: "Tabla escrita" });
      expect(heading).toHaveAccessibleDescription(/Se reemplazó la tabla anterior\.$/);
      expect(heading).not.toHaveAccessibleDescription(/Se borr/);
    });

    it("Crear: el resultado dice que se creó la tabla", async () => {
      vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue(preflightResult("postgresql"));
      render(<WritingHarness onExport={vi.fn()} />);
      selectFormat("postgresql");
      await fillConnection("db.local", "ana", "secret");
      fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
      await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));
      fireEvent.click(screen.getByRole("button", { name: "Exportar a PostgreSQL" }));
      expect(screen.getByRole("heading", { name: "Tabla escrita" })).toHaveAccessibleDescription(/Se creó la tabla\.$/);
    });

    it("la confirmación de Reemplazar solo se puede dar tras el análisis", async () => {
      render(<DeliveryHarness onExport={vi.fn()} />);
      selectFormat("postgresql");
      await fillConnection("db.local", "ana", "secret");
      fireEvent.click(screen.getByRole("radio", { name: /^Reemplazar la tabla/ }));
      const box = screen.getByRole("checkbox", { name: /Entiendo que se borrará el contenido actual de public\.dataset si ya existe|Entiendo que se borrará el contenido actual de public\.ventas si ya existe/ });
      expect(box).toBeDisabled();
      expect(screen.getByText(/Se podrá confirmar cuando analices la compatibilidad/)).toBeInTheDocument();
    });
  });

  it("un contrato fallido ofrece Corregir en Limpiar si hay adónde ir", () => {
    const onReview = vi.fn();
    render(<DeliveryPhase
      dataset={dataset}
      contract={{
        kind: "with_contract",
        rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
        gate: { kind: "ready", result: failingNotNull },
      }}
      exportState={{ kind: "idle" }}
      onContractAction={() => undefined}
      onExport={vi.fn()}
      onCancelExport={vi.fn()}
      onReviewPreparation={onReview}
    />);
    fireEvent.click(screen.getByRole("button", { name: "Corregir en Limpiar" }));
    expect(onReview).toHaveBeenCalledOnce();
  });

  it("el contrato fallido se anuncia una sola vez: el título recibe el foco y la caja no es una región de estado", async () => {
    vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(failingNotNull);
    render(<DeliveryHarness onExport={vi.fn()} initialContract={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    }} />);
    expect(screen.queryByRole("button", { name: "Corregir en Limpiar" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    const title = await screen.findByRole("heading", { name: "Contrato fallido" });
    await waitFor(() => expect(title).toHaveFocus());
    expect(title).toHaveAccessibleDescription("1 de 1 regla falló · 2 filas comprobadas");
    expect(title.closest(".quality-gate")).not.toHaveAttribute("role");
    expect(screen.getByText(localeText("1 incumplimiento entre 2 elementos evaluados (50.0%)"))).toBeInTheDocument();
  });

  it("mientras el título del contrato fallido tiene el foco, el motivo junto al botón no anuncia y luego vuelve a hacerlo", async () => {
    vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(failingNotNull);
    render(<DeliveryHarness onExport={vi.fn()} initialContract={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    }} />);
    const reason = document.getElementById("export-blocked-reason")!;
    expect(reason).not.toHaveAttribute("aria-live");
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    const title = await screen.findByRole("heading", { name: "Contrato fallido" });
    await waitFor(() => expect(title).toHaveFocus());
    expect(reason).toHaveAttribute("aria-live", "off");
    expect(reason).toHaveTextContent("corrige los datos en Limpiar o ajusta la regla 1");
    // The «Calidad» line says the contract failed instead of «se comprobará».
    expect(qualitySummary()).toHaveTextContent("1 regla incumplida");
    fireEvent.blur(title);
    expect(reason).not.toHaveAttribute("aria-live");
  });

  it("la línea «Calidad» dice la verdad: sin validar aún, concordancia singular y aprobado", async () => {
    vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(passingNotNull);
    render(<DeliveryHarness onExport={vi.fn()} initialContract={{
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "idle" },
    }} />);
    expect(qualitySummary()).toHaveTextContent("1 regla se comprobará");
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    await waitFor(() => expect(qualitySummary()).toHaveTextContent("1 regla cumplida"));
  });

  it("«Validar calidad» solo dice «Recomendado» si Columnia propone comprobaciones", () => {
    const { unmount } = render(<DeliveryHarness onExport={vi.fn()} />);
    const label = () => screen.getByRole("radio", { name: /^Validar calidad/ }).closest("label")!;
    expect(label()).not.toHaveTextContent("Recomendado");
    expect(label()).toHaveTextContent("Columnia no propone comprobaciones para estos datos; añades las tuyas");
    unmount();
    render(<DeliveryHarness
      onExport={vi.fn()}
      suggestedRules={[{ column: "total", kind: "not_null", maxInvalid: 0 }]}
    />);
    expect(label()).toHaveTextContent("Recomendado");
  });

  it("deriva el motor ODBC del formato remoto seleccionado", async () => {
    const preflight = vi.spyOn(bridge, "preflightDatabaseExport")
      .mockImplementation(async (target) => preflightResult(target.kind));
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    for (const format of ["mysql", "sqlserver"] as const) {
      selectFormat(format);
      await fillConnection("localhost");
      fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
      await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));
    }
    expect(preflight.mock.calls.map(([target]) => target.kind)).toEqual(["mysql", "sqlserver"]);
  });

  it("descarta un preflight cuando cambia el destino durante la petición", async () => {
    let resolvePreflight: (result: RemoteExportPreflight) => void = () => undefined;
    const pending = new Promise<RemoteExportPreflight>((resolve) => {
      resolvePreflight = resolve;
    });
    vi.spyOn(bridge, "preflightDatabaseExport").mockReturnValue(pending);
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("mysql");
    await fillConnection("A");
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await fillConnection("B");
    resolvePreflight(preflightResult("mysql"));
    await Promise.resolve();
    expect(screen.queryByText("Comprobación previa completa para dataset.")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Exportar a MySQL" })).toHaveAttribute("aria-disabled", "true");
  });

  it("bloquea la exportación cuando el preflight detecta un conflicto de política", async () => {
    vi.spyOn(bridge, "preflightDatabaseExport").mockResolvedValue(preflightResult("postgresql", false));
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("postgresql");
    await fillConnection("localhost");
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Comprobación previa bloqueada");
    expect(screen.getByRole("alert")).toHaveTextContent("La tabla ya existe");
    expect(screen.getByRole("button", { name: "Exportar a PostgreSQL" })).toHaveAttribute("aria-disabled", "true");
  });

  it("relee presets, verifica el esquema y exige volver a autorizar una política replace", async () => {
    const summary = {
      id: "0123456789abcdef0123456789abcdef",
      name: "Destino analítico",
      format: "postgresql" as const,
      updatedAt: "2026-09-14T00:00:00Z",
      selectedColumnCount: 2,
      remote: true,
    };
    const preset: bridge.DeliveryPreset = {
      version: 1,
      name: summary.name,
      format: "postgresql",
      selectedColumns: ["total", "cliente_antiguo"],
      privacyMode: "hash",
      databaseTarget: {
        kind: "postgresql",
        schema: "analytics",
        table: "ventas",
        tablePolicy: "replace",
      },
    };
    const list = vi.spyOn(bridge, "listDeliveryPresets").mockResolvedValue([summary]);
    vi.spyOn(bridge, "openDeliveryPreset").mockResolvedValue(preset);
    render(<DeliveryHarness onExport={vi.fn()} />);

    fireEvent.click(screen.getByText("Configuraciones de entrega guardadas"));
    await waitFor(() => expect(list).toHaveBeenCalledOnce());
    fireEvent.change(screen.getByRole("combobox", { name: "Configuración guardada" }), {
      target: { value: summary.id },
    });
    fireEvent.click(screen.getByRole("button", { name: "Abrir y verificar" }));

    expect(await screen.findByText(/El esquema guardado no coincide exactamente/)).toBeInTheDocument();
    expect(screen.getByText(/Faltan: cliente_antiguo/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar tras revisar esquema" }));

    expect(screen.getByRole("combobox", { name: "Formato de exportación" })).toHaveValue("postgresql");
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toHaveValue("hash");
    expect(screen.getByLabelText("Esquema de destino")).toHaveValue("analytics");
    expect(screen.getByLabelText("Tabla")).toHaveValue("ventas");
    // A saved configuration never brings back «Reemplazar».
    expect(screen.getByRole("radio", { name: /^Crear una tabla nueva/ })).toBeChecked();
    expect(screen.getByRole("radio", { name: /^Reemplazar la tabla/ })).not.toBeChecked();
    expect(screen.getByLabelText("Servidor")).toHaveValue("");
    expect(screen.getByText(/La configuración proponía reemplazar la tabla/)).toHaveTextContent("Se cargó «Crear una tabla nueva»");
    expect(screen.getByRole("button", { name: "Exportar a PostgreSQL" })).toHaveAttribute("aria-disabled", "true");
  });

  it("expone los parámetros de una regla avanzada según su tipo", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "allowed_values" },
    });

    expect(screen.getByRole("textbox", { name: "Valores permitidos regla 1" })).toBeInTheDocument();
    expect(screen.getByText("Un valor por línea; se compara sin transformar.")).toBeInTheDocument();
  });

  it("expone operadores y dos columnas para comparar columnas", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "column_compare" },
    });

    expect(screen.getByRole("combobox", { name: "Columna izquierda comparar regla 1" })).toHaveValue("total");
    expect(screen.getByRole("combobox", { name: "Operador comparar regla 1" })).toHaveValue("eq");
    expect(screen.getByRole("combobox", { name: "Columna derecha comparar regla 1" })).toHaveValue("limite");
    fireEvent.change(screen.getByRole("combobox", { name: "Operador comparar regla 1" }), {
      target: { value: "lte" },
    });
    expect(screen.getByRole("combobox", { name: "Operador comparar regla 1" })).toHaveValue("lte");
  });

  it("expone claves y valores para integridad referencial simple y compuesta", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "referential_integrity" },
    });

    expect(screen.getByRole("checkbox", { name: "Columna referencial total, regla 1" })).toBeChecked();
    expect(screen.getByRole("textbox", { name: "Valores permitidos de referencia regla 1" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("checkbox", { name: "Columna referencial limite, regla 1" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Valores permitidos de referencia regla 1" }), {
      target: { value: "[10,12]\n[20,20]" },
    });

    expect(screen.getByRole("checkbox", { name: "Columna referencial limite, regla 1" })).toBeChecked();
    expect(screen.getByRole("textbox", { name: "Valores permitidos de referencia regla 1" })).toHaveValue("[10,12]\n[20,20]");
  });

  it("expone la dirección de monotonicidad", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "monotonic" },
    });

    const direction = screen.getByRole("combobox", { name: "Dirección monotónica regla 1" });
    expect(direction).toHaveValue("increasing");
    fireEvent.change(direction, { target: { value: "decreasing" } });
    expect(direction).toHaveValue("decreasing");
  });

  it("expone controles de agregación y reconciliación", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    const kind = screen.getByRole("combobox", { name: "Comprobación regla 1" });
    fireEvent.change(kind, { target: { value: "aggregate_check" } });

    expect(screen.getByRole("combobox", { name: "Agregación regla 1" })).toHaveValue("sum");
    const maxInvalid = screen.queryByRole("spinbutton", { name: "Incumplimientos máximos regla 1" });
    if (maxInvalid) {
      // UX-19: emptying the field keeps it empty, then «5» is 5, not «05».
      fireEvent.change(maxInvalid, { target: { value: "" } });
      expect(maxInvalid).toHaveValue(null);
      fireEvent.change(maxInvalid, { target: { value: "5" } });
      expect(maxInvalid).toHaveValue(5);
    }
    // UX-19: a new aggregate check starts empty and asks for the value.
    expect(screen.getByRole("spinbutton", { name: "Valor esperado agregado regla 1" })).toHaveValue(null);
    expect(screen.getByText(/indica un valor esperado/)).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Referencias numéricas opcionales regla 1" })).toBeInTheDocument();
    fireEvent.change(screen.getByRole("combobox", { name: "Agregación regla 1" }), {
      target: { value: "max" },
    });
    expect(screen.getByRole("combobox", { name: "Agregación regla 1" })).toHaveValue("max");

    fireEvent.change(kind, { target: { value: "aggregate_reconciliation" } });
    expect(screen.getByRole("combobox", { name: "Columna izquierda agregada regla 1" })).toHaveValue("total");
    expect(screen.getByRole("combobox", { name: "Columna derecha agregada regla 1" })).toHaveValue("limite");
    expect(screen.getByRole("spinbutton", { name: "Tolerancia absoluta agregada regla 1" })).toBeInTheDocument();
    expect(screen.getByRole("spinbutton", { name: "Tolerancia relativa agregada regla 1" })).toBeInTheDocument();
  });

  it("expone controles de línea base para distribution_drift", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "distribution_drift" },
    });

    const baseline = screen.getByRole("textbox", { name: "Línea base numérica regla 1" });
    expect(baseline).toBeInTheDocument();
    fireEvent.change(baseline, { target: { value: "10\n20" } });
    const threshold = screen.getByRole("spinbutton", { name: "Umbral de drift regla 1" });
    fireEvent.change(threshold, { target: { value: "2" } });
    expect(baseline).toHaveValue("10\n20");
    expect(threshold).toHaveValue(2);
  });

  it("expone límites de fecha para date_range", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "date_range" },
    });
    fireEvent.change(screen.getByLabelText("Columna regla 1"), { target: { value: "fecha" } });
    fireEvent.change(screen.getByLabelText("Fecha mínima regla 1"), { target: { value: "2024-01-01" } });
    fireEvent.change(screen.getByLabelText("Fecha máxima regla 1"), { target: { value: "2024-12-31" } });

    expect(screen.getByLabelText("Fecha mínima regla 1")).toHaveValue("2024-01-01");
    expect(screen.getByLabelText("Fecha máxima regla 1")).toHaveValue("2024-12-31");
  });

  it("expone la condición y la subregla then de conditional", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "conditional" },
    });

    expect(screen.getByRole("combobox", { name: "Columna condición regla 1" })).toHaveValue("total");
    expect(screen.getByRole("combobox", { name: "Operador condición regla 1" })).toHaveValue("eq");
    expect(screen.getByRole("textbox", { name: "Valor condición regla 1" })).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Columna objetivo conditional regla 1" })).toHaveValue("total");

    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación then regla 1" }), {
      target: { value: "allowed_values" },
    });
    expect(screen.getByRole("textbox", { name: "Valores permitidos then regla 1" })).toBeInTheDocument();
  });

  it("expone el contrato de esquema y sus restricciones estructurales", () => {
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), {
      target: { value: "schema_contract" },
    });

    expect(screen.getByRole("textbox", { name: "Columnas requeridas esquema regla 1" })).toBeInTheDocument();
    expect(screen.getByRole("checkbox", {
      name: "Permitir columnas adicionales esquema regla 1",
    })).toBeChecked();
    expect(screen.getByRole("textbox", { name: "Orden requerido, opcional esquema regla 1" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("checkbox", {
      name: "Permitir columnas adicionales esquema regla 1",
    }));
    expect(screen.getByRole("checkbox", {
      name: "Permitir columnas adicionales esquema regla 1",
    })).not.toBeChecked();
  });

  it("cubre los editores de parámetros y sus transiciones de regla", () => {
    const validate = vi.spyOn(bridge, "validateQualityRules").mockReturnValue(new Promise(() => undefined));
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("radio", { name: /^Exportar sin validar/ }));
    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    const kind = screen.getByRole("combobox", { name: "Comprobación regla 1" });

    fireEvent.change(screen.getByRole("spinbutton", { name: "Incumplimientos máximos regla 1" }), {
      target: { value: "2" },
    });
    fireEvent.change(kind, { target: { value: "numeric_range" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Mínimo inclusivo regla 1" }), {
      target: { value: "1" },
    });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Máximo inclusivo regla 1" }), {
      target: { value: "" },
    });
    fireEvent.change(kind, { target: { value: "allowed_values" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Valores permitidos regla 1" }), {
      target: { value: "ok\npending" },
    });
    fireEvent.change(kind, { target: { value: "regex" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Patrón regular regla 1" }), {
      target: { value: "^ok$" },
    });
    fireEvent.change(kind, { target: { value: "dtype" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Tipo esperado regla 1" }), {
      target: { value: "integer" },
    });

    fireEvent.change(kind, { target: { value: "aggregate_check" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Valor esperado agregado regla 1" }), {
      target: { value: "10" },
    });
    fireEvent.change(screen.getByRole("textbox", { name: "Referencias numéricas opcionales regla 1" }), {
      target: { value: "10\n20" },
    });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Tolerancia absoluta agregada regla 1" }), {
      target: { value: "1" },
    });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Tolerancia relativa agregada regla 1" }), {
      target: { value: "0.1" },
    });

    fireEvent.change(kind, { target: { value: "aggregate_reconciliation" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna izquierda agregada regla 1" }), {
      target: { value: "limite" },
    });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna derecha agregada regla 1" }), {
      target: { value: "estado" },
    });
    fireEvent.change(kind, { target: { value: "column_compare" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna izquierda comparar regla 1" }), {
      target: { value: "limite" },
    });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna derecha comparar regla 1" }), {
      target: { value: "estado" },
    });

    fireEvent.change(kind, { target: { value: "conditional" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna condición regla 1" }), {
      target: { value: "estado" },
    });
    fireEvent.change(screen.getByRole("combobox", { name: "Operador condición regla 1" }), {
      target: { value: "ne" },
    });
    fireEvent.change(screen.getByRole("textbox", { name: "Valor condición regla 1" }), {
      target: { value: "pending" },
    });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna objetivo conditional regla 1" }), {
      target: { value: "limite" },
    });
    const thenKind = screen.getByRole("combobox", { name: "Comprobación then regla 1" });
    fireEvent.change(thenKind, { target: { value: "numeric_range" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Mínimo then regla 1" }), {
      target: { value: "1" },
    });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Máximo then regla 1" }), {
      target: { value: "2" },
    });
    fireEvent.change(thenKind, { target: { value: "allowed_values" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Valores permitidos then regla 1" }), {
      target: { value: "ok" },
    });
    fireEvent.change(thenKind, { target: { value: "regex" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Patrón regular then regla 1" }), {
      target: { value: "^ok$" },
    });
    fireEvent.change(thenKind, { target: { value: "dtype" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Tipo esperado then regla 1" }), {
      target: { value: "string" },
    });

    fireEvent.change(kind, { target: { value: "schema_contract" } });
    fireEvent.change(screen.getByRole("textbox", { name: "Columnas requeridas esquema regla 1" }), {
      target: { value: "total\nestado" },
    });
    fireEvent.change(screen.getByRole("textbox", { name: "Orden requerido, opcional esquema regla 1" }), {
      target: { value: "total\nestado" },
    });

    expect(screen.getByRole("textbox", { name: "Columnas requeridas esquema regla 1" })).toHaveValue("total\nestado");
    expect(screen.getByRole("textbox", { name: "Orden requerido, opcional esquema regla 1" })).toHaveValue("total\nestado");
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    expect(validate).toHaveBeenCalledOnce();
    const [rule] = validate.mock.calls[0][0];
    expect(rule).toMatchObject({
      kind: "schema_contract",
      columns: ["total", "estado"],
      requiredOrder: ["total", "estado"],
    });
    // Changing the kind drops the parameters of the previous kinds.
    for (const leftover of ["values", "pattern", "then", "when", "expected", "referenceValues", "dtype"] as const) {
      expect(rule[leftover]).toBeUndefined();
    }
  });

  it("guarda el contrato activo como documento Columnia v1", async () => {
    const save = vi.spyOn(bridge, "saveQualityRulesDocument").mockResolvedValue({
      format: "columnia-quality-rules",
      version: 1,
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
    });
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} />);

    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Guardar contrato" }));

    await waitFor(() => expect(getStateStatus()).toHaveTextContent("Contrato guardado"));
    expect(getStateStatus()).toHaveTextContent("Columnia v1");
    expect(getStateStatus()).toHaveTextContent("1 reglas");
    expect(save).toHaveBeenCalledWith([
      { column: "total", kind: "not_null", maxInvalid: 0 },
    ]);
  });

  it("muestra los estados fallido, desactualizado y de error del gate", async () => {
    const result = {
      passed: false,
      rowCount: 2,
      totalRules: 1,
      failedRules: 1,
      rules: [{
        column: "total",
        kind: "not_null" as const,
        maxInvalid: 0,
        checkedCount: 2,
        invalidCount: 1,
        invalidPct: 50,
        passed: false,
      }],
    };
    vi.spyOn(bridge, "validateQualityRules").mockResolvedValue(result);
    const failedContract: DeliveryContractState = {
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "ready", result },
    };
    const onExport = vi.fn();
    render(<DeliveryHarness onExport={onExport} initialContract={failedContract} />);
    expect(screen.getByRole("heading", { name: "Contrato fallido" })).toBeInTheDocument();
    expect(screen.getByText("Problemas detectados")).toBeInTheDocument();
    expect(screen.getByText("Valores nulos · total")).toBeInTheDocument();
    expect(screen.getByText(localeText("1 incumplimiento entre 2 elementos evaluados (50.0%)"))).toBeInTheDocument();
    // «Qué se exige» names the rule by number and marks it as broken in text.
    expect(screen.getByText("Regla 1:").closest("li")).toHaveTextContent(/No se cumple\.$/);
    // The same validation is not run again unchanged: the reason says what to do.
    const validateButton = screen.getByRole("button", { name: "Validar y exportar CSV" });
    expect(validateButton).toHaveAttribute("aria-disabled", "true");
    expect(document.getElementById("export-blocked-reason"))
      .toHaveTextContent("Para exportar, corrige los datos en Limpiar o ajusta la regla 1.");
    fireEvent.click(validateButton);
    expect(bridge.validateQualityRules).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Revisar regla 1" }));
    const failedRule = document.getElementById("quality-rule-1");
    expect(document.activeElement).toBe(failedRule);
    expect(failedRule).toHaveAttribute("aria-invalid", "true");
    expect(failedRule).toHaveAttribute("data-failed", "true");
    expect(within(failedRule!).getByText("Regla 1 · no se cumplió")).toBeInTheDocument();

    const staleContract: DeliveryContractState = {
      ...failedContract,
      gate: { kind: "stale", result },
    };
    cleanup();
    render(<DeliveryHarness onExport={onExport} initialContract={staleContract} />);
    expect(screen.getByRole("heading", { name: "Resultado desactualizado" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Revisar regla 1" })).not.toBeInTheDocument();

    vi.restoreAllMocks();
    vi.spyOn(bridge, "validateQualityRules").mockRejectedValue(new Error("gate no disponible"));
    cleanup();
    render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Validar y exportar CSV" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("gate no disponible"));
    expect(onExport).not.toHaveBeenCalled();
  });

  it("maneja importaciones y guardados cancelados, nulos y fallidos", async () => {
    const onExport = vi.fn();
    const pick = vi.spyOn(bridge, "pickQualityRulesMigration").mockResolvedValue(null);
    render(<DeliveryHarness onExport={onExport} />);
    fireEvent.click(screen.getByRole("radio", { name: /^Validar calidad/ }));
    fireEvent.click(screen.getByRole("button", { name: "Importar contrato" }));
    await waitFor(() => expect(pick).toHaveBeenCalledOnce());
    expect(screen.queryByText("Importación revisada")).not.toBeInTheDocument();

    pick.mockRejectedValueOnce(new Error("archivo ilegible"));
    fireEvent.click(screen.getByRole("button", { name: "Importar contrato" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("archivo ilegible"));

    const save = vi.spyOn(bridge, "saveQualityRulesDocument").mockResolvedValue(null);
    fireEvent.click(screen.getByRole("button", { name: "Guardar contrato" }));
    await waitFor(() => expect(save).toHaveBeenCalledOnce());
    expect(screen.queryByText("Contrato guardado")).not.toBeInTheDocument();

    save.mockRejectedValueOnce(new Error("carpeta no disponible"));
    fireEvent.click(screen.getByRole("button", { name: "Guardar contrato" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("carpeta no disponible"));
  });

  it("presenta el progreso de exportación, permite cancelarlo y muestra resultados", async () => {
    const onCancelExport = vi.fn();
    const loading: DeliveryExportState = {
      kind: "loading",
      format: "csv",
      progress: { operation: "export", stage: "Escribiendo", percent: 40 },
      cancellation: "available",
    };
    render(<DeliveryHarness onExport={vi.fn()} exportState={loading} onCancelExport={onCancelExport} />);
    expect(screen.getByRole("heading", { name: "Exportando datos" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onCancelExport).toHaveBeenCalledOnce();

    cleanup();
    render(<DeliveryHarness onExport={vi.fn()} exportState={{ ...loading, cancellation: "requested" }} />);
    expect(screen.getByRole("button", { name: "Cancelando…" })).toBeDisabled();

    cleanup();
    render(<DeliveryHarness
      onExport={vi.fn()}
      recipeDraft={recipeDraft}
      preparationChanges={["Espacios exteriores recortados", "Encabezados normalizados"]}
      exportState={{
        kind: "success",
        result: {
          fileName: "entrega.zip",
          fileSizeBytes: 2048,
          format: "Paquete Columnia",
          protectedColumnCount: 1,
          protectedColumns: ["email"],
          replacedControlCellCount: 0,
        },
      }}
    />);
    const result = screen.getByRole("region", { name: "Copia lista" });
    const heading = within(result).getByRole("heading", { name: "Copia lista" });
    // A result found when the stage mounts does not steal the focus; its heading is described by one sentence.
    expect(heading).not.toHaveFocus();
    expect(heading).toHaveAccessibleDescription(/^Se guardó entrega\.zip\./);
    expect(result).not.toHaveAttribute("aria-live");
    // Three or four lines, not a mosaic of tiles.
    expect(result.querySelectorAll(".delivery-result__facts > div")).toHaveLength(3);
    expect(within(result).getByText("Archivo").nextElementSibling).toHaveTextContent(/^entrega\.zip · Paquete Columnia · 2[.,]0 KiB$/);
    expect(within(result).getByText("sin validar: salida confirmada sin reglas de calidad")).toBeInTheDocument();
    expect(within(result).getByText("1 columna: email")).toBeInTheDocument();
    expect(within(result).getByText("Incluye dataset.csv, dictionary.json, recipe.json, delivery-summary.md y manifest.json.")).toBeInTheDocument();
    // While the result shows, it holds the only primary action; the export button becomes secondary.
    const again = screen.getByRole("button", { name: "Exportar otra copia" });
    expect(again).toHaveClass("secondary-action");
    expect(again).not.toHaveClass("primary-action");
    expect(screen.getByRole("button", { name: "Abrir carpeta" })).toHaveClass("primary-action");
    fireEvent.click(within(result).getByText("Ver los cambios de Limpiar incluidos (2)"));
    expect(within(result).getByText("Espacios exteriores recortados")).toBeInTheDocument();
    const openLastExport = vi.spyOn(bridge, "openLastExport").mockResolvedValue(undefined);
    fireEvent.click(screen.getByRole("button", { name: "Abrir carpeta" }));
    await waitFor(() => expect(openLastExport).toHaveBeenCalledOnce());
    expect(screen.getByText("Carpeta de exportación abierta.")).toBeInTheDocument();
    openLastExport.mockRejectedValueOnce(new Error("salida eliminada"));
    fireEvent.click(screen.getByRole("button", { name: "Abrir carpeta" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("No se pudo abrir la carpeta de exportación."));
    // A bundle is not a file Power BI opens directly.
    expect(screen.queryByRole("button", { name: "Abrir esta copia en Power BI" })).not.toBeInTheDocument();

    cleanup();
    render(<DeliveryHarness
      onExport={vi.fn()}
      exportState={{
        kind: "success",
        result: {
          fileName: "ventas.csv",
          fileSizeBytes: 2048,
          format: "CSV",
          protectedColumnCount: 0,
          protectedColumns: [],
          replacedControlCellCount: 0,
        },
      }}
    />);
    const openInPowerBi = vi.spyOn(bridge, "openLastExportInPowerBi").mockResolvedValue(false);
    fireEvent.click(screen.getByRole("button", { name: "Abrir esta copia en Power BI" }));
    await waitFor(() => expect(openInPowerBi).toHaveBeenCalledOnce());
    expect(screen.getByText(/Power BI Desktop se abre con esta copia. Para abrirla se guardó a su lado un archivo de conexión .pbids/)).toBeInTheDocument();
    expect(screen.queryByText(/saltos de línea/)).not.toBeInTheDocument();
    openInPowerBi.mockResolvedValueOnce(true);
    fireEvent.click(screen.getByRole("button", { name: "Abrir esta copia en Power BI" }));
    expect(await screen.findByRole("note")).toHaveTextContent("Algunas celdas tienen saltos de línea");
    openInPowerBi.mockRejectedValueOnce(new Error("Power BI Desktop no está instalado."));
    fireEvent.click(screen.getByRole("button", { name: "Abrir esta copia en Power BI" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Power BI Desktop no está instalado."));

    cleanup();
    render(<DeliveryHarness onExport={vi.fn()} exportState={{ kind: "cancelled" }} />);
    expect(getStateStatus()).toHaveTextContent("Exportación cancelada");
    expect(getStateStatus()).toHaveTextContent("datos preparados siguen disponibles");

    cleanup();
    render(<DeliveryHarness onExport={vi.fn()} exportState={{ kind: "error", message: "disco lleno" }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("No se pudo crear la copia");
    expect(screen.getByRole("alert")).toHaveTextContent("disco lleno");
    expect(screen.getByRole("alert")).toHaveTextContent("datos preparados siguen disponibles");

    cleanup();
    render(<DeliveryHarness onExport={vi.fn()} exportState={{
      kind: "error",
      message: "No se pudo confirmar si la entrega se guardó: puede haberse guardado completa.",
      uncertain: true,
    }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Resultado incierto.");
    expect(screen.getByRole("alert")).not.toHaveTextContent("No se pudo crear la copia");

    // AUD-030: the decision is the flag, not the wording of the message.
    cleanup();
    render(<DeliveryHarness onExport={vi.fn()} exportState={{
      kind: "error",
      message: "Puede haberse guardado, dice un texto cualquiera.",
    }} />);
    expect(screen.getByRole("alert")).toHaveTextContent("No se pudo crear la copia");
    expect(screen.getByRole("alert")).not.toHaveTextContent("Resultado incierto.");
  });

  it("al terminar una exportación lleva el foco al resultado y lo marca como anterior al cambiar de destino", () => {
    function ExportingDelivery() {
      const [exportState, setExportState] = useState<DeliveryExportState>({ kind: "idle" });
      return <DeliveryPhase
        dataset={dataset}
        contract={{ kind: "without_contract", confirmation: "confirmed", gate: { kind: "idle" } }}
        exportState={exportState}
        onContractAction={vi.fn()}
        onExport={() => setExportState({
          kind: "success",
          result: {
            fileName: "ventas.csv", fileSizeBytes: 2048, format: "CSV", rowCount: 2,
            protectedColumnCount: 0, protectedColumns: [], replacedControlCellCount: 0,
          },
        })}
        onCancelExport={vi.fn()}
      />;
    }
    const scrollIntoView = vi.fn();
    Element.prototype.scrollIntoView = scrollIntoView;
    render(<ExportingDelivery />);
    selectFormat("csv");
    fireEvent.click(screen.getByRole("button", { name: "Exportar CSV" }));

    const heading = screen.getByRole("heading", { name: "Copia lista" });
    expect(heading).toHaveFocus();
    expect(heading).toHaveAttribute("tabindex", "-1");
    expect(scrollIntoView).toHaveBeenCalled();
    expect(screen.getByText("Filas").nextElementSibling).toHaveTextContent("2 filas");

    // Another destination: the result stays as the previous one and gives the primary action back.
    choosePowerBi();
    expect(screen.queryByRole("heading", { name: "Copia lista" })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Copia anterior" })).toHaveAccessibleDescription(/antes de cambiar el destino/);
    expect(screen.getByRole("button", { name: /^Exportar y abrir en Power BI$/ })).toHaveClass("primary-action");
    expect(screen.getByRole("button", { name: "Abrir carpeta" })).toHaveClass("secondary-action");
  });

  it("cubre cambios de regla, tolerancias, columnas y eliminación", () => {
    const onContractAction = vi.fn();
    function ControlledDelivery() {
      const [contract, setContract] = useState<DeliveryContractState>({
        kind: "with_contract",
        rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
        gate: { kind: "idle" },
      });
      return <DeliveryPhase
        dataset={dataset}
        contract={contract}
        exportState={{ kind: "idle" }}
        onContractAction={(action) => {
          onContractAction(action);
          setContract((current) => reduceDeliveryContract(current, action));
        }}
        onExport={vi.fn()}
        onCancelExport={vi.fn()}
      />;
    }
    render(<ControlledDelivery />);
    fireEvent.click(screen.getByRole("button", { name: "Editar reglas" }));
    const kind = screen.getByRole("combobox", { name: "Comprobación regla 1" });
    fireEvent.change(screen.getByRole("combobox", { name: "Tolerancia regla 1" }), { target: { value: "both" } });
    fireEvent.change(screen.getByRole("spinbutton", { name: "Porcentaje máximo regla 1" }), { target: { value: "5" } });
    fireEvent.change(kind, { target: { value: "unique_together" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Columna compuesta limite, regla 1" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Comprobación regla 1" }), { target: { value: "column_compare" } });
    fireEvent.change(screen.getByRole("combobox", { name: "Columna derecha comparar regla 1" }), { target: { value: "estado" } });
    const ruleChanges = onContractAction.mock.calls
      .map(([action]) => action)
      .filter((action) => action.kind === "rules_changed");
    expect(ruleChanges.at(1)?.rules[0]).toMatchObject({ maxInvalidPct: 5 });
    expect(ruleChanges.at(-1)?.rules).toEqual([
      expect.objectContaining({ kind: "column_compare", columns: ["total", "estado"] }),
    ]);
    expect(ruleChanges.at(-1)?.rules[0].values).toBeUndefined();
    fireEvent.click(screen.getByRole("button", { name: "Eliminar regla 1" }));
    expect(onContractAction).toHaveBeenLastCalledWith({ kind: "rules_changed", rules: [] });
    expect(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" })).toBeInTheDocument();
  });

  it("cubre la cancelación y el error al cancelar una validación de calidad", async () => {
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    const loadingContract: DeliveryContractState = {
      kind: "with_contract",
      rules: [{ column: "total", kind: "not_null", maxInvalid: 0 }],
      gate: { kind: "loading" },
    };
    render(<DeliveryHarness onExport={vi.fn()} initialContract={loadingContract} />);

    fireEvent.click(screen.getByRole("button", { name: "Cancelar validación" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("qualityValidation"));
    expect(screen.getByRole("button", { name: "Esperando cancelación…" })).toBeDisabled();

    cleanup();
    cancel.mockRejectedValueOnce(new Error("cancelación no disponible"));
    render(<DeliveryHarness onExport={vi.fn()} initialContract={loadingContract} />);
    fireEvent.click(screen.getByRole("button", { name: "Cancelar validación" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("cancelación no disponible"));
    expect(screen.getByRole("button", { name: "Cancelar validación" })).toBeEnabled();
  });

  it("expone los estados de error, motor inesperado y cancelación del preflight", async () => {
    const preflight = vi.spyOn(bridge, "preflightDatabaseExport");
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", {
      name: "Confirmo que quiero exportar sin validar la calidad",
    }));
    selectFormat("postgresql");
    await fillConnection("localhost");

    preflight.mockResolvedValueOnce(preflightResult("mysql"));
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("no corresponde al motor"));

    preflight.mockRejectedValueOnce(new Error("ODBC no disponible"));
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("ODBC no disponible"));

    let resolvePreflight!: (result: RemoteExportPreflight) => void;
    preflight.mockReturnValueOnce(new Promise((resolve) => {
      resolvePreflight = resolve;
    }));
    fireEvent.click(screen.getByRole("button", { name: "Analizar compatibilidad" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Cancelar análisis" })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Cancelar análisis" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("databasePreflight"));
    resolvePreflight(preflightResult("postgresql"));
    await waitFor(() => expect(getStateStatus()).toHaveTextContent("Comprobación previa completa"));
  });

  it("muestra una cancelación y un error del catálogo de presets", async () => {
    let resolveCatalog!: (value: bridge.DeliveryPresetSummary[]) => void;
    const list = vi.spyOn(bridge, "listDeliveryPresets").mockReturnValue(new Promise((resolve) => {
      resolveCatalog = resolve;
    }));
    const cancel = vi.spyOn(bridge, "cancelOperation").mockResolvedValue(undefined);
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByText("Configuraciones de entrega guardadas"));
    await waitFor(() => expect(list).toHaveBeenCalledOnce());
    fireEvent.click(screen.getByRole("button", { name: "Cancelar carga" }));
    await waitFor(() => expect(cancel).toHaveBeenCalledWith("deliveryPresetCatalog"));
    expect(getStateStatus()).toHaveTextContent("Se canceló la carga de las configuraciones guardadas.");

    resolveCatalog([]);
    const retry = screen.getByRole("button", { name: "Reintentar catálogo" });
    list.mockRejectedValueOnce(new Error("catálogo no disponible"));
    fireEvent.click(retry);
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("catálogo no disponible"));
  });

  it("guarda, aplica y elimina un preset de entrega con el esquema actual", async () => {
    const summary: bridge.DeliveryPresetSummary = {
      id: "0123456789abcdef0123456789abcdef",
      name: "Cierre mensual",
      format: "csv",
      updatedAt: "2026-09-14T00:00:00Z",
      selectedColumnCount: dataset.columns.length,
      remote: false,
    };
    const save = vi.spyOn(bridge, "saveDeliveryPreset").mockResolvedValue(summary);
    const remove = vi.spyOn(bridge, "deleteDeliveryPreset").mockResolvedValue(undefined);
    vi.spyOn(bridge, "listDeliveryPresets").mockResolvedValue([]);
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByText("Configuraciones de entrega guardadas"));
    await waitFor(() => expect(screen.getByRole("note")).toHaveTextContent("Aún no hay configuraciones guardadas."));
    fireEvent.change(screen.getByRole("textbox", { name: "Nombre de la configuración" }), {
      target: { value: "  Cierre mensual  " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Guardar configuración" }));
    await waitFor(() => expect(screen.getByText(/Configuración guardada en este equipo/)).toBeInTheDocument());
    expect(save).toHaveBeenCalledWith(null, expect.objectContaining({
      name: "Cierre mensual",
      format: "csv",
      selectedColumns: ["total", "limite", "estado", "fecha"],
      privacyMode: "none",
    }));
    expect(screen.getByRole("button", { name: "Aplicar configuración verificada" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Aplicar configuración verificada" }));
    expect(screen.getByText("Configuración comprobada con las columnas actuales.")).toBeInTheDocument();

    // UX-18: with a preset selected, «Guardar como nuevo» creates another one
    // and the plain button says it updates the selected one.
    expect(screen.getByRole("button", { name: "Actualizar configuración" })).toBeInTheDocument();
    fireEvent.change(screen.getByRole("textbox", { name: "Nombre de la configuración" }), { target: { value: "Cierre trimestral" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar como nuevo" }));
    await waitFor(() => expect(save).toHaveBeenLastCalledWith(null, expect.objectContaining({ name: "Cierre trimestral" })));

    fireEvent.click(screen.getByRole("button", { name: "Eliminar configuración" }));
    await waitFor(() => expect(remove).toHaveBeenCalledWith(summary.id));
    expect(screen.getByText("Configuración eliminada de este equipo.")).toBeInTheDocument();
  });

  it("un preset de script T-SQL guarda la tabla, el modo y la clave, y no acorta una clave que falta", async () => {
    const summary: bridge.DeliveryPresetSummary = {
      id: "0123456789abcdef0123456789abcdef",
      name: "Carga semanal",
      format: "sqlserver_script",
      updatedAt: "2026-11-01T00:00:00Z",
      selectedColumnCount: 2,
      remote: false,
    };
    const save = vi.spyOn(bridge, "saveDeliveryPreset").mockResolvedValue(summary);
    vi.spyOn(bridge, "listDeliveryPresets").mockResolvedValue([summary]);
    const stored: bridge.DeliveryPreset = {
      version: 1,
      name: summary.name,
      format: "sqlserver_script",
      selectedColumns: ["id_pedido", "total"],
      privacyMode: "none",
      sqlServerScript: { schema: "ventas", table: "Pedidos", mode: "upsert", keyColumns: ["id_pedido", "total"], textSize: "fitted" },
    };
    vi.spyOn(bridge, "openDeliveryPreset").mockResolvedValue(stored);
    render(<DeliveryHarness onExport={vi.fn()} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" }));
    selectFormat("sqlserver_script");
    const target = screen.getByRole("group", { name: "Tabla en SQL Server" });
    fireEvent.change(within(target).getByRole("textbox", { name: "Tabla" }), { target: { value: "Pedidos" } });
    fireEvent.click(within(target).getByRole("radio", { name: /^Actualizar por clave/ }));
    fireEvent.click(within(target).getByRole("checkbox", { name: "total" }));

    fireEvent.click(screen.getByText("Configuraciones de entrega guardadas"));
    fireEvent.change(screen.getByRole("textbox", { name: "Nombre de la configuración" }), { target: { value: "Carga semanal" } });
    fireEvent.click(screen.getByRole("button", { name: "Guardar configuración" }));
    await waitFor(() => expect(save).toHaveBeenCalledWith(null, expect.objectContaining({
      format: "sqlserver_script",
      sqlServerScript: { schema: "", table: "Pedidos", mode: "upsert", keyColumns: ["total"], textSize: "fitted" },
    })));

    // The stored key has a column these data lack: the key is cleared, never shortened to «total».
    fireEvent.click(within(target).getByRole("radio", { name: /^Crear una tabla nueva/ }));
    fireEvent.click(screen.getByRole("button", { name: "Abrir y verificar" }));
    fireEvent.click(await screen.findByRole("button", { name: "Aplicar tras revisar esquema" }));
    expect(screen.getByText(/La clave de la configuración guardada \(id_pedido\) no está en estos datos/)).toBeInTheDocument();
    expect(within(target).getByRole("radio", { name: /^Actualizar por clave/ })).toBeChecked();
    expect(within(target).getByRole("textbox", { name: "Esquema" })).toHaveValue("ventas");
    expect(within(target).getByRole("checkbox", { name: "total" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "Exportar script T-SQL" })).toHaveAttribute("aria-disabled", "true");
  });
});

describe("recorrido en una columna (2026-11-14)", () => {
  it("no numera pasos ni pide «Siguiente»", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    expect(screen.getByRole("heading", { level: 2, name: "Guarda una copia" })).toBeInTheDocument();
    const numbered = screen.getAllByRole("heading").filter((heading) => /^\d\. /.test(heading.textContent ?? ""));
    expect(numbered).toEqual([]);
    expect(screen.queryByRole("button", { name: /^Siguiente/ })).not.toBeInTheDocument();
  });

  it("el único botón primario va después de la frase de lo que se exporta", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    const primaries = document.querySelectorAll(".primary-action");
    expect(primaries).toHaveLength(1);
    const summary = screen.getByRole("region", { name: "Vas a exportar" });
    expect(summary).toHaveTextContent("2 filas · 4 columnas · CSV");
    expect(summary).toHaveTextContent("El original no se modifica.");
    expect(summary.querySelector("dl")).toBeNull();
    expect(summary.compareDocumentPosition(primaries[0]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // No fixed copy of the button and no height published for one.
    expect(document.documentElement.style.getPropertyValue("--delivery-commit-height")).toBe("");
  });
});

describe("Entregar en una pantalla (tres pasos)", () => {
  const rules: QualityRule[] = [{ column: "total", kind: "not_null", maxInvalid: 0 }];
  const fold = (name: string) => document.querySelector<HTMLDetailsElement>(`details.delivery-${name}`)!;

  it("pliega «Cambiar» y «Más opciones», y la línea «Calidad» dice el estado", () => {
    render(<DeliveryHarness onExport={vi.fn()} initialContract={{ kind: "with_contract", rules, gate: { kind: "idle" } }} />);
    expect(fold("quality").open).toBe(false);
    expect(fold("more").open).toBe(false);
    expect(qualitySummary()).toHaveTextContent("Calidad 1 regla se comprobará");
    expect(screen.getByRole("button", { name: "Editar reglas" })).not.toBeVisible();
    expect(screen.getByRole("button", { name: "Validar y exportar CSV" })).toBeVisible();
  });

  it("deja a la vista la confirmación de exportar sin validar", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    expect(qualitySummary()).toHaveTextContent("Sin reglas");
    const confirmation = screen.getByRole("checkbox", { name: "Confirmo que quiero exportar sin validar la calidad" });
    expect(confirmation).toBeVisible();
    expect(confirmation).not.toBeChecked();
    fireEvent.click(confirmation);
    expect(qualitySummary()).toHaveTextContent("Se exportará sin validar");
  });

  it("deja fuera del desplegable la regla inválida y el contrato fallido, y «Revisar regla» lo abre", () => {
    const failing: QualityRule[] = [{ column: "total", kind: "regex", pattern: "" }];
    const { unmount } = render(<DeliveryHarness onExport={vi.fn()} initialContract={{ kind: "with_contract", rules: failing, gate: { kind: "idle" } }} />);
    expect(screen.getByRole("alert")).toBeVisible();
    expect(qualitySummary()).toHaveTextContent("Hay una regla que corregir");
    unmount();

    render(<DeliveryHarness onExport={vi.fn()} initialContract={{ kind: "with_contract", rules, gate: { kind: "ready", result: failingNotNull } }} />);
    expect(screen.getByRole("heading", { name: "Contrato fallido" })).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Revisar regla 1" }));
    expect(fold("quality").open).toBe(true);
    expect(document.activeElement).toBe(document.getElementById("quality-rule-1"));
  });

  it("sin columnas detectadas la protección queda en «Más opciones» y no hay sección de datos personales", () => {
    render(<DeliveryHarness onExport={vi.fn()} />);
    const select = screen.getByRole("combobox", { name: "Protección de datos personales" });
    expect(fold("more")).toContainElement(select);
    expect(screen.queryByRole("region", { name: "Datos personales" })).not.toBeInTheDocument();
    fireEvent.change(select, { target: { value: "mask" } });
    expect(screen.getByRole("combobox", { name: "Protección de datos personales" })).toBe(select);
    expect(fold("more").querySelector("summary")).toHaveTextContent("protección de datos activada");
  });

  it("con columnas detectadas muestra protección y confirmación sin marcar, fuera de los desplegables", () => {
    render(<DeliveryHarness onExport={vi.fn()} personalDataColumns={["email"]} />);
    const section = screen.getByRole("region", { name: "Datos personales" });
    expect(section).toHaveTextContent("email");
    expect(section).toContainElement(screen.getByRole("combobox", { name: "Protección de datos personales" }));
    expect(within(section).getByRole("checkbox", { name: /sin enmascarar ni aplicar hash/ })).not.toBeChecked();
    expect(fold("more")).not.toContainElement(section);
  });
});
